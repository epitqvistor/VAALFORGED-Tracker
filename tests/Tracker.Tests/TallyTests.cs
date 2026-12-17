public sealed class TallyTests
{
    readonly List<TallyInfo> _told = [];

    [Fact]
    public void Tells_at_first_and_then_only_what_is_new()
    {
        var tally = new Tally(1000);
        tally.Tell(1000, _told.Add);
        tally.Tell(1000, _told.Add);
        tally.Killed(0);
        tally.Killed(0);
        tally.Killed(3);
        tally.Tell(1250, _told.Add);
        tally.Tell(1250, _told.Add);
        Assert.Equal([new(0, 0, 0, 0, 0), new(2, 0, 0, 1, 250)], _told);
    }

    [Fact]
    public void Spent_gold_is_no_gold_found()
    {
        var tally = new Tally(1000);
        tally.Tell(400, _told.Add);
        tally.Tell(450, _told.Add);
        Assert.Equal([0, 50], _told.Select(t => t.Gold));
    }

    [Fact]
    public void Nothing_is_told_after_the_last_line()
    {
        var tally = new Tally(0);
        tally.Killed(1);
        tally.Tell(0, _told.Add, last: true);
        tally.Killed(1);
        tally.Tell(99, _told.Add);
        Assert.Equal([new(0, 1, 0, 0, 0)], _told);
    }
}
