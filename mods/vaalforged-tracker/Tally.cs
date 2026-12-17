/// <summary>What was killed and how much gold came in since the last line about it.</summary>
/// <param name="Kills">Normal, magic, rare and unique monsters.</param>
public sealed record TallyInfo(int Normal, int Magic, int Rare, int Unique, long Gold);

/// <summary>
/// Counts a player's kills and gold in one area. Gold has no hook: what the account holds is compared with what it held before, and only
/// what came in counts. Lines are written under the lock that closes the tally, so none can land after its player left.
/// </summary>
public sealed class Tally(long gold)
{
    readonly Lock _gate = new();
    readonly int[] _kills = new int[4];
    long _held = gold;
    bool _told, _closed;

    /// <param name="rarity">0 normal, 1 magic, 2 rare, 3 unique.</param>
    public void Killed(int rarity)
    {
        lock (_gate) _kills[Math.Clamp(rarity, 0, 3)]++;
    }

    /// <summary>Writes what is new. The first time also when nothing is: then the program knows that there is a count.</summary>
    public void Tell(long gold, Action<TallyInfo> write, bool last = false)
    {
        lock (_gate)
        {
            if (_closed) return;
            _closed = last;
            long came = Math.Max(0, gold - _held);
            _held = gold;
            if (_told && came == 0 && _kills.AsSpan().IndexOfAnyExcept(0) < 0) return;
            _told = true;
            var info = new TallyInfo(_kills[0], _kills[1], _kills[2], _kills[3], came);
            Array.Clear(_kills);
            write(info);
        }
    }
}
