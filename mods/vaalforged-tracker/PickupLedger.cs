/// <summary>The ground of an area as <see cref="PickupLedger{T}"/> needs it.</summary>
public interface IGround<T> where T : class
{
    bool WasTaken(uint id);
    IReadOnlyList<(uint Id, T Item)> All();
}

/// <summary>
/// Decides which clicks on ground items became pickups. The server has no "picked up" hook, and it carries a click out in
/// the background, so the ledger compares the ground before and after. An item counts when its id is gone and the same
/// object is not lying there under a new id (a full inventory drops it again). Items are compared by reference: two equal
/// items in one cell are two items.
/// </summary>
/// <param name="count">The size of an item's stack.</param>
/// <param name="remainder">(clicked, other): how many are left when other is what stayed of clicked, else 0.</param>
public sealed class PickupLedger<T>(Func<T, int> count, Func<T, T, int> remainder) where T : class
{
    const long ForgetAfterMs = 10_000, ConfirmAfterMs = 100;

    sealed class Click(T item, HashSet<uint> before, long at)
    {
        public readonly T Item = item;
        public readonly HashSet<uint> Before = before;
        public readonly long At = at;
        public long? GoneAt;
    }

    readonly Dictionary<uint, Click> _clicks = [];
    volatile bool _pending;

    /// <summary>Whether a click waits for its outcome; cheap, for a hot path.</summary>
    public bool HasPending => _pending;

    public void Clicked(uint id, T item, IGround<T> ground, long nowMs)
    {
        HashSet<uint> before = [.. ground.All().Select(g => g.Id)];
        lock (_clicks)
        {
            // Clicking again while the item still lies there renews the wait; one already gone keeps its first click.
            if (_clicks.TryGetValue(id, out var earlier) && earlier.GoneAt is not null) return;
            _clicks[id] = new(item, before, nowMs);
            _pending = true;
        }
    }

    /// <summary>The pickups certain by now. <paramref name="leaving"/>: the last chance, nothing is checked twice.</summary>
    public IReadOnlyList<(T Item, int Count)> Settle(IGround<T> ground, long nowMs, bool leaving)
    {
        if (!_pending) return [];
        List<(T, int)> sure = [];
        lock (_clicks)
        {
            var lying = ground.All();
            foreach (var (id, click) in _clicks.ToList())
            {
                if (!ground.WasTaken(id))
                {
                    if (leaving || nowMs - click.At > ForgetAfterMs) _clicks.Remove(id);
                    continue;
                }
                if (lying.Any(g => ReferenceEquals(g.Item, click.Item)))
                {
                    _clicks.Remove(id);
                    continue;
                }
                click.GoneAt ??= nowMs;
                if (!leaving && nowMs - click.GoneAt < ConfirmAfterMs) continue;
                _clicks.Remove(id);
                int left = lying.Where(g => !click.Before.Contains(g.Id)).Select(g => remainder(click.Item, g.Item)).FirstOrDefault(n => n > 0);
                int taken = count(click.Item) - left;
                if (taken > 0) sure.Add((click.Item, taken));
            }
            _pending = _clicks.Count > 0;
        }
        return sure;
    }
}
