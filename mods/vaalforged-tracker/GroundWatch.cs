/// <summary>
/// Notices items that left the ground without the player clicking them: another mod took them for the player (an aura
/// that loots currency, a pet, an auto-stash). The server has no hook for that, so the watch compares the ground from one
/// look to the next, and remembers each drop as it falls, so an item taken the moment it dropped counts too. Clicked items are
/// left to <see cref="PickupLedger{T}"/>. Only a player alone in the area is watched:
/// with others there, an item that left may be theirs.
/// </summary>
/// <param name="count">The size of an item's stack.</param>
/// <param name="remainder">(gone, other): how many are left when other is what stayed of gone, else 0.</param>
public sealed class GroundWatch<T>(Func<T, int> count, Func<T, T, int> remainder) where T : class
{
    const double Every = 0.25;
    /// <summary>This many gone at once with nothing left lying is the game clearing the ground (a Simulacrum wave
    /// destroys every item on it), not a mod picking items up: those leave what they do not want.</summary>
    const int Clear = 5;

    readonly Dictionary<uint, T> _lying = [];
    readonly HashSet<uint> _now = [];
    readonly HashSet<uint> _clicked = [];
    readonly HashSet<T> _clickedItems = new(ReferenceEqualityComparer.Instance);
    readonly HashSet<T> _seen = new(ReferenceEqualityComparer.Instance);
    readonly List<T> _dropped = [];
    readonly Lock _lock = new();
    bool _known;
    double _since;

    /// <summary>The player clicked this item: whether it is picked up is for the ledger to say.</summary>
    public void Clicked(uint id, T item)
    {
        lock (_lock)
        {
            _clicked.Add(id);
            _clickedItems.Add(item);
        }
    }

    /// <summary>An item just fell to the ground for the player, before any other mod could take it.</summary>
    public void Dropped(T item)
    {
        lock (_lock) _dropped.Add(item);
    }

    /// <summary>Whether it is time for the next look, with the seconds since the last call.</summary>
    public bool Due(double seconds)
    {
        lock (_lock)
        {
            _since += seconds;
            if (_since < Every) return false;
            _since = 0;
            return true;
        }
    }

    /// <summary>What was taken for the player since the last look. <paramref name="lying"/>: the items that count, as they lie now.</summary>
    public IReadOnlyList<(T Item, int Count)> Look(IReadOnlyList<(uint Id, T Item)> lying, bool alone)
    {
        lock (_lock)
        {
            List<(T, int)>? taken = null;
            if (!alone)
            {
                _lying.Clear();
                _clicked.Clear();
                _clickedItems.Clear();
                _dropped.Clear();
                _known = false;
                return [];
            }
            _now.Clear();
            _seen.Clear();
            foreach (var (id, item) in lying)
            {
                _now.Add(id);
                _seen.Add(item);
            }
            if (_known)
            {
                foreach (var (id, item) in _lying)
                {
                    if (_now.Contains(id) || _clicked.Contains(id) || _clickedItems.Contains(item)) continue;
                    // Put down again under a new id: an inventory without room for it.
                    if (_seen.Contains(item)) continue;
                    int left = lying.Where(g => !_lying.ContainsKey(g.Id)).Select(g => remainder(item, g.Item)).FirstOrDefault(n => n > 0);
                    int n = count(item) - left;
                    if (n > 0) (taken ??= []).Add((item, n));
                }
            }
            // Dropped since the last look and gone before it: taken the moment it fell.
            foreach (var item in _dropped)
            {
                if (_seen.Contains(item) || _clickedItems.Contains(item) || _lying.Values.Contains(item, ReferenceEqualityComparer.Instance)) continue;
                if (count(item) > 0) (taken ??= []).Add((item, count(item)));
            }
            _dropped.Clear();
            _lying.Clear();
            foreach (var (id, item) in lying) _lying[id] = item;
            _clicked.IntersectWith(_now);
            _clickedItems.IntersectWith(_seen);
            _known = true;
            if (taken is { Count: >= Clear } && lying.Count == 0) return [];
            return taken ?? [];
        }
    }
}
