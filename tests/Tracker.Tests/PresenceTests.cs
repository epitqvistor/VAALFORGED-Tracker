using Xunit;

public class PresenceTests
{
    readonly List<string> _lines = [];
    readonly Presence<string> _here = new(everyMs: 30_000);

    void Beat(long now, Func<string, bool>? gone = null) => _here.Beat(now, gone ?? (_ => false), p => _lines.Add($"alive {p} {now}"));

    [Fact]
    public void A_player_who_does_nothing_still_gets_a_line_every_30_seconds()
    {
        _here.Enter("Ash", 0, () => _lines.Add("enter"));
        for (long now = 5_000; now <= 60_000; now += 5_000) Beat(now);
        Assert.Equal(["enter", "alive Ash 30000", "alive Ash 60000"], _lines);
    }

    [Fact]
    public void The_second_leave_of_one_area_change_is_not_written()
    {
        _here.Enter("Ash", 0, () => { });
        _here.Leave("Ash", () => _lines.Add("left the area"));
        _here.Leave("Ash", () => _lines.Add("disconnected"));
        Assert.Equal(["left the area"], _lines);
    }

    [Fact]
    public void No_line_comes_after_the_player_left()
    {
        _here.Enter("Ash", 0, () => { });
        _here.Leave("Ash", () => { });
        Beat(90_000);
        Assert.Empty(_lines);
    }

    [Fact]
    public void A_player_met_after_a_reload_of_the_mod_counts_as_here()
    {
        _here.Seen("Ash", 1_000);
        _here.Seen("Ash", 20_000);
        Beat(30_000);
        Beat(31_000);
        _here.Leave("Ash", () => _lines.Add("left"));
        Assert.Equal(["alive Ash 31000", "left"], _lines);
    }

    [Fact]
    public void A_closed_player_is_forgotten()
    {
        _here.Enter("Ash", 0, () => { });
        Beat(40_000, gone: _ => true);
        Beat(80_000);
        Assert.Empty(_lines);
    }
}
