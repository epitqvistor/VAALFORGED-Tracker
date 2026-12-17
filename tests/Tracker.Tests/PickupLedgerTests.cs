public class PickupLedgerTests
{
    sealed record Thing(int X, int Y, string Kind, int Count);

    sealed class FakeGround : IGround<Thing>
    {
        readonly Dictionary<uint, Thing> _items = [];
        uint _next = 100;
        public uint Add(Thing t) { _items[_next] = t; return _next++; }
        public void Take(uint id) => _items.Remove(id);
        public bool WasTaken(uint id) => id < _next && !_items.ContainsKey(id);
        public IReadOnlyList<(uint Id, Thing Item)> All() => [.. _items.Select(e => (e.Key, e.Value))];
    }

    readonly FakeGround _ground = new();
    readonly PickupLedger<Thing> _ledger = new(t => t.Count,
        (clicked, other) => other.Count < clicked.Count && other == clicked with { Count = other.Count } ? other.Count : 0);

    (uint Id, Thing Item) Click(int count, long now = 0)
    {
        var item = new Thing(3, 4, "chaos", count);
        uint id = _ground.Add(item);
        _ledger.Clicked(id, item, _ground, now);
        return (id, item);
    }

    IReadOnlyList<(Thing Item, int Count)> Settle(long? at = null, bool leaving = false) => _ledger.Settle(_ground, _now = at ?? _now + 200, leaving);
    long _now;

    [Fact]
    public void Taken_item_counts_after_two_checks()
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        Assert.Empty(Settle());
        Assert.Equal([(item, 5)], Settle());
        Assert.Empty(Settle());
        Assert.False(_ledger.HasPending);
    }

    [Fact]
    public void Leaving_settles_at_once()
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        Assert.Equal([(item, 5)], Settle(leaving: true));
    }

    [Theory, InlineData(false), InlineData(true)]
    public void Full_inventory_redrop_is_not_a_pickup(bool leaving)
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        _ground.Add(item);
        Assert.Empty(Settle(leaving: leaving));
        Assert.Empty(Settle(leaving: leaving));
        Assert.Empty(Settle(leaving: leaving));
    }

    [Fact]
    public void A_redrop_between_the_two_checks_is_not_a_pickup()
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        Assert.Empty(Settle());
        _ground.Add(item);
        Assert.Empty(Settle());
        Assert.Empty(Settle());
    }

    [Fact]
    public void Part_of_a_stack_counts_what_was_taken()
    {
        var (id, item) = Click(20);
        _ground.Take(id);
        _ground.Add(item with { Count = 13 });
        Settle();
        Assert.Equal([(item, 7)], Settle());
    }

    [Fact]
    public void Remainder_picked_up_later_counts_itself()
    {
        var (id, item) = Click(20);
        _ground.Take(id);
        var rest = item with { Count = 13 };
        uint restId = _ground.Add(rest);
        Settle();
        Assert.Equal([(item, 7)], Settle());
        _ledger.Clicked(restId, rest, _ground, _now);
        _ground.Take(restId);
        Settle();
        Assert.Equal([(rest, 13)], Settle());
    }

    [Fact]
    public void Identical_twin_in_the_same_cell_is_not_a_remainder()
    {
        _ground.Add(new Thing(3, 4, "chaos", 5));
        _ground.Add(new Thing(3, 4, "chaos", 2));
        var (id, item) = Click(5);
        _ground.Take(id);
        Settle();
        Assert.Equal([(item, 5)], Settle());
    }

    [Fact]
    public void Second_click_does_not_count_twice()
    {
        var (id, item) = Click(5);
        _ledger.Clicked(id, item, _ground, 50);
        _ground.Take(id);
        Settle();
        Assert.Equal([(item, 5)], Settle());
        Assert.Empty(Settle());
    }

    [Fact]
    public void Click_without_outcome_is_forgotten()
    {
        var (id, _) = Click(5);
        Assert.Empty(Settle(10_001));
        Assert.False(_ledger.HasPending);
        _ground.Take(id);
        Settle();
        Assert.Empty(Settle());
    }

    [Fact]
    public void Long_walk_still_counts()
    {
        var (id, item) = Click(5);
        Assert.Empty(Settle(8_000));
        _ground.Take(id);
        Settle(9_000);
        Assert.Equal([(item, 5)], Settle(9_100));
    }

    [Fact]
    public void Taken_item_is_not_lost_when_the_next_check_comes_late()
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        Settle(9_000);
        Assert.Equal([(item, 5)], Settle(25_000));
    }

    [Fact]
    public void Two_checks_closer_than_100_ms_are_one()
    {
        var (id, item) = Click(5);
        _ground.Take(id);
        Assert.Empty(Settle(1_000));
        Assert.Empty(Settle(1_050));
        Assert.Equal([(item, 5)], Settle(1_100));
    }
}
