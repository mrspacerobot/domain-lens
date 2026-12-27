package resort.weather;

import java.util.List;

interface Source extends AutoCloseable {
    int LIMIT = 10;

    int fetch(String resort);
}

record Snowfall(String resort, int centimetres) implements Comparable<Snowfall> {
    public int compareTo(Snowfall other) {
        return Integer.compare(centimetres, other.centimetres);
    }
}

enum Depth implements Comparable<Depth>, java.io.Serializable {
    LOW(1),
    HIGH(50);

    private final int cm;

    Depth(int cm) {
        this.cm = cm;
    }
}

class Cache {
}

public class SnowGateway extends Cache implements Source {
    private final List<Snowfall> seen;

    public SnowGateway(List<Snowfall> seen) {
        this.seen = seen;
    }

    @Override
    public int fetch(String resort) {
        return fetch(resort, 0);
    }

    public int fetch(String resort, int fallback) {
        return seen.stream()
                .filter(snow -> snow.resort().equals(resort))
                .mapToInt(Snowfall::centimetres)
                .findFirst()
                .orElse(fallback);
    }

    @Override
    public void close() {
        seen.clear();
    }
}
