//! Bringing up one Neovim with the document, the baseline and the annotations.

use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};

use rmpv::Value;

use crate::document::{Document, LineEnding};
use crate::neovim::{Incoming, Neovim};
use crate::process::OLDEST;
use crate::rpc;
use crate::theme;

const HOST: &str = include_str!("../lua/host.lua");
const VIEW: &str = include_str!("../lua/view.lua");
const REVEAL: &str = include_str!("../lua/reveal.lua");
const CONTROLS: &str = include_str!("../lua/controls.lua");

#[derive(Debug, Clone)]
pub struct Flag {
    /// Zero-based line of the current source that the reason stands above.
    pub row: usize,
    pub text: String,
}

/// What Neovim is given, and keeps only as display or buffer state.
pub struct Contents<'a> {
    /// Only its extension matters to Neovim, for syntax highlighting.
    pub name: &'a str,
    pub baseline: &'a str,
    pub document: &'a Document,
    pub saved: Option<&'a Document>,
    pub flag: &'a Flag,
}

pub struct Channel<'a> {
    pub inbox: &'a Receiver<Incoming>,
    pub sender: &'a Sender<Incoming>,
    pub backlog: &'a mut VecDeque<Incoming>,
}

pub struct Launch<'a> {
    pub program: &'a Path,
    pub home: &'a Path,
    pub instance: u32,
    pub size: (u16, u16),
}

pub fn open(
    launch: Launch<'_>,
    contents: Contents<'_>,
    channel: Channel<'_>,
) -> io::Result<Neovim> {
    let id = (launch.instance, channel.sender.clone());
    let mut neovim = Neovim::start(launch.program, launch.home, id)?;
    let mut call = |method: &str, params| {
        let answers = (channel.inbox, &mut *channel.backlog);
        neovim.call(answers, method, params)
    };
    let api = call("nvim_get_api_info", Vec::new())?;
    let client = check_version(&api)?;
    call("nvim_ui_attach", attach_arguments(launch.size))?;
    let buffer = call("nvim_exec_lua", lua(HOST, host_options(client, &contents)))?;
    call("nvim_exec_lua", lua(VIEW, view_options(client, &contents)))?;
    call("nvim_exec_lua", lua(REVEAL, Value::Nil))?;
    call("nvim_exec_lua", lua(CONTROLS, Value::Nil))?;
    let attach = vec![buffer, true.into(), Value::Map(Vec::new())];
    call("nvim_buf_attach", attach)?;
    Ok(neovim)
}

fn lua(code: &str, argument: Value) -> Vec<Value> {
    vec![code.into(), Value::Array(vec![argument])]
}

fn attach_arguments((width, height): (u16, u16)) -> Vec<Value> {
    let options = rpc::map(vec![("rgb", true.into()), ("ext_linegrid", true.into())]);
    vec![width.into(), height.into(), options]
}

/// Returns our channel number from `nvim_get_api_info`.
pub fn check_version(api: &Value) -> io::Result<u64> {
    let unexpected = || io::Error::other("unexpected answer from Neovim");
    let parts = api.as_array().ok_or_else(unexpected)?;
    let version = parts.get(1).and_then(|info| rpc::field(info, "version"));
    let version = version.ok_or_else(unexpected)?;
    let number = |name| rpc::field(version, name).and_then(Value::as_u64);
    let found = (
        number("major").ok_or_else(unexpected)?,
        number("minor").ok_or_else(unexpected)?,
    );
    if found < OLDEST {
        let message = format!(
            "Domain Lens needs Neovim {}.{} or newer; found {}.{}",
            OLDEST.0, OLDEST.1, found.0, found.1
        );
        return Err(io::Error::new(io::ErrorKind::Unsupported, message));
    }
    parts.first().and_then(Value::as_u64).ok_or_else(unexpected)
}

fn lines(document: &Document) -> Value {
    let lines = document.lines.iter();
    Value::Array(lines.map(|line| Value::Binary(line.clone())).collect())
}

fn host_options(client: u64, contents: &Contents<'_>) -> Value {
    let mut options = vec![
        ("channel", client.into()),
        ("name", format!("domainlens://{}", contents.name).into()),
        ("current", document_options(contents.document)),
    ];
    if let Some(saved) = contents.saved {
        options.push(("saved", document_options(saved)));
    }
    rpc::map(options)
}

fn document_options(document: &Document) -> Value {
    let format = document.format;
    let fileformat = match format.ending {
        LineEnding::Lf => "unix",
        LineEnding::CrLf => "dos",
    };
    rpc::map(vec![
        ("lines", lines(document)),
        ("fileformat", fileformat.into()),
        ("eol", format.final_newline.into()),
        ("bomb", format.bom.into()),
        ("empty", format.blank_is_empty.into()),
    ])
}

fn view_options(client: u64, contents: &Contents<'_>) -> Value {
    let flag = rpc::map(vec![
        ("row", (contents.flag.row as u64).into()),
        ("text", contents.flag.text.as_str().into()),
    ]);
    let colors = [
        ("background", theme::BACKGROUND),
        ("text", theme::TEXT),
        ("muted", theme::MUTED),
        ("mint", theme::MINT),
        ("orange", theme::ORANGE),
        ("added", theme::ADDED),
        ("removed", theme::REMOVED),
        ("selected", theme::SELECTED),
    ];
    let colors = colors.map(|(name, rgb)| (name, Value::from(rgb)));
    let blank_is_empty = contents.document.format.blank_is_empty;
    rpc::map(vec![
        ("channel", client.into()),
        ("baseline", contents.baseline.into()),
        ("blank_is_empty", blank_is_empty.into()),
        ("flag", flag),
        ("colors", rpc::map(colors.to_vec())),
    ])
}
