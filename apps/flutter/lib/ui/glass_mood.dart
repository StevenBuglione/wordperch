import '../domain/glass_tone.dart';
import '../domain/settling.dart';
import 'glass_look.dart';

class GlassMood {
  GlassMood(this.look)
    : pale = look.pale,
      _page = look.rest,
      _seen = look.rest,
      ink = Settling(look.pale ? 1 : 0),
      _small = [
        for (final part
            in look
                .toneOf(
                  mean: look.rest,
                  seen: look.rest,
                  pale: look.pale,
                  large: false,
                )
                .parts)
          Settling(part),
      ];

  final GlassLook look;
  final Settling ink;
  final List<Settling> _small;
  bool pale;
  double _page, _seen;
  var _met = false;

  void see(double page, double seen) {
    final met = _met;
    _met = true;
    _page = page;
    _seen = seen;
    pale = look.turning.next(pale: pale, mean: page);
    ink.aim = pale ? 1 : 0;
    final wanted = look
        .toneOf(mean: page, seen: seen, pale: pale, large: false)
        .parts;
    for (var i = 0; i < wanted.length; i++) {
      _small[i].aim = wanted[i];
    }
    if (!met) _all((part) => part.arrive());
  }

  void _all(void Function(Settling part) act) {
    act(ink);
    _small.forEach(act);
  }

  bool step(Duration since, {required bool still}) {
    if (ink.settled && _small.every((part) => part.settled)) return false;
    final seconds = since.inMicroseconds.clamp(0, 50000) / 1e6;
    _all((part) => still ? part.arrive() : part.step(seconds));
    return true;
  }

  GlassTone toneFor(double shortestSide) {
    final share = GlassTone.largeness(shortestSide);
    GlassTone small() =>
        GlassTone.fromParts([for (final part in _small) part.value]);
    if (share <= 0) return small();
    final large = look.toneOf(
      mean: _page,
      seen: _seen,
      pale: look.pale,
      large: true,
    );
    return share >= 1 ? large : GlassTone.mix(small(), large, share);
  }

  bool paleFor(double shortestSide) =>
      GlassTone.largeness(shortestSide) > .5 ? look.pale : ink.value > .5;
}
