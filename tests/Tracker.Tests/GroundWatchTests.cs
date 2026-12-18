public class GroundWatchTests
{
    sealed record Thing(int X, int Y, string Kind, int Count);

    readonly GroundWatch<Thing> _watch = new(t => t.Count,
        (gone, other) => other.Count < gone.Count && other == gone with { Count = other.Count } ? other.Count : 0);

    static readonly Thing Chaos = new(3, 4, "chaos", 5);
    static readonly Thing Card = new(8, 1, "card", 1);

    IReadOnlyList<(Thing Item, int Count)> Look(bool alone = true, params (uint Id, Thing Item)[] lying) => _watch.Look(lying, alone);

    [Fact]
    public void Gone_without_a_click_was_taken_for_the_player()
    {
        Assert.Empty(Look(true, (100, Chaos), (101, Card)));
        Assert.Equal([(Chaos, 5)], Look(true, (101, Card)));
        Assert.Equal([(Card, 1)], Look());
        Assert.Empty(Look());
    }

    [Fact]
    public void A_clicked_item_is_left_to_the_ledger()
    {
        Look(true, (100, Chaos));
        _watch.Clicked(100, Chaos);
        Assert.Empty(Look());
    }

    [Fact]
    public void A_click_does_not_outlive_its_item()
    {
        _watch.Clicked(100, Chaos);
        Look(true, (101, Card));
        Look(true, (100, Chaos), (101, Card));
        Assert.Equal([(Chaos, 5)], Look(true, (101, Card)));
    }

    [Fact]
    public void Put_down_again_under_a_new_id_is_not_taken()
    {
        Look(true, (100, Chaos));
        Assert.Empty(Look(true, (105, Chaos)));
    }

    [Fact]
    public void Only_the_part_of_a_stack_that_left_counts()
    {
        Look(true, (100, Chaos));
        Assert.Equal([(Chaos, 3)], Look(true, (106, Chaos with { Count = 2 })));
    }

    [Fact]
    public void What_lay_there_before_the_first_look_is_not_counted()
    {
        Assert.Empty(Look(true, (101, Card)));
        Assert.Empty(Look(true, (101, Card)));
    }

    [Fact]
    public void With_others_in_the_area_nothing_counts_and_it_starts_again_alone()
    {
        Look(true, (100, Chaos), (101, Card));
        Assert.Empty(Look(false, (101, Card)));
        Assert.Empty(Look(true));
        Assert.Empty(Look(true, (102, Chaos)));
        Assert.Equal([(Chaos, 5)], Look(true));
    }

    [Fact]
    public void Taken_the_moment_it_dropped_still_counts()
    {
        Look(true, (101, Card));
        _watch.Dropped(Chaos);
        Assert.Equal([(Chaos, 5)], Look(true, (101, Card)));
        Assert.Empty(Look(true, (101, Card)));
    }

    [Fact]
    public void A_drop_still_lying_is_watched_from_then_on()
    {
        Look(true);
        _watch.Dropped(Chaos);
        Assert.Empty(Look(true, (100, Chaos)));
        Assert.Equal([(Chaos, 5)], Look(true));
    }

    [Fact]
    public void A_drop_clicked_before_the_look_is_left_to_the_ledger()
    {
        Look(true);
        _watch.Dropped(Chaos);
        _watch.Clicked(100, Chaos);
        Assert.Empty(Look(true));
    }

    [Fact]
    public void A_drop_counts_before_the_first_look_too()
    {
        _watch.Dropped(Chaos);
        Assert.Equal([(Chaos, 5)], Look(true));
    }

    [Fact]
    public void A_drop_with_others_in_the_area_does_not_count()
    {
        Look(true);
        _watch.Dropped(Chaos);
        Assert.Empty(Look(false));
        Assert.Empty(Look(true));
    }

    static (uint, Thing)[] Pile(uint from, int n) => [.. Enumerable.Range(0, n).Select(i => (from + (uint)i, new Thing(i, i, "map", 1)))];

    [Fact]
    public void The_game_clearing_the_whole_ground_is_not_a_pickup()
    {
        Look(true, Pile(100, 6));
        Assert.Empty(Look(true));
        Assert.Empty(Look(true));
    }

    [Fact]
    public void A_clear_takes_the_drops_since_the_last_look_with_it()
    {
        Look(true, Pile(100, 3));
        _watch.Dropped(Chaos);
        _watch.Dropped(Card);
        Assert.Empty(Look(true));
    }

    [Fact]
    public void Many_taken_with_something_left_lying_still_count()
    {
        var pile = Pile(100, 6);
        Look(true, [.. pile, (200, Card)]);
        Assert.Equal(6, Look(true, (200, Card)).Count);
    }

    [Fact]
    public void A_few_taken_that_empty_the_ground_still_count()
    {
        Look(true, Pile(100, 2));
        Assert.Equal(2, Look(true).Count);
    }

    [Fact]
    public void Looks_four_times_a_second()
    {
        Assert.False(_watch.Due(0.1));
        Assert.False(_watch.Due(0.1));
        Assert.True(_watch.Due(0.1));
        Assert.False(_watch.Due(0.1));
        Assert.True(_watch.Due(1.0));
        Assert.False(_watch.Due(0.2));
    }
}
