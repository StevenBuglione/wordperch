import 'dart:async';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../cover_colors.dart';
import '../tones.dart';
import 'glow_picture.dart';
import 'heading.dart';

typedef GlowLoad = Future<GlowSource?> Function();

class CouchGlow extends ChangeNotifier {
  static const _most = 8;
  final _kept = <String, ui.Image>{};
  final _changed = StreamController<void>.broadcast(sync: true);
  String? _asked, _shown;
  ui.Image? now, before;
  double _amount = 1;
  Timer? _waiting;
  bool _gone = false;

  double get amount => _amount;
  set amount(double value) {
    if (value == _amount) return;
    _amount = value;
    if (value >= 1 && before != null) before = null;
    notifyListeners();
  }

  String? get asked => _asked;

  void show(String id, GlowLoad load, {Duration after = Duration.zero}) {
    if (id == _asked) return;
    _asked = id;
    _waiting?.cancel();
    if (_kept[id] case final ready? when after == Duration.zero) {
      return _place(id, ready);
    }
    _waiting = Timer(after, () => unawaited(_load(id, load)));
  }

  Future<void> _load(String id, GlowLoad load) async {
    final known = _kept[id];
    if (known != null) return _place(id, known);
    final source = await load();
    if (source == null || _gone || id != _asked) return source?.dispose();
    final picture = await GlowPicture.draw(source);
    source.dispose();
    if (_gone) return picture.dispose();
    _kept.remove(id)?.dispose();
    _kept[id] = picture;
    if (id == _asked) _place(id, picture);
    _tidy();
  }

  void _tidy() {
    for (final id in [..._kept.keys]) {
      if (_kept.length <= _most) return;
      final picture = _kept[id];
      if (picture == now || picture == before) continue;
      _kept.remove(id)?.dispose();
    }
  }

  void _place(String id, ui.Image picture) {
    if (id == _shown) return;
    _shown = id;
    before = now;
    now = picture;
    _amount = 0;
    notifyListeners();
    _changed.add(null);
  }

  @override
  void dispose() {
    _gone = true;
    _waiting?.cancel();
    unawaited(_changed.close());
    for (final picture in _kept.values) {
      picture.dispose();
    }
    super.dispose();
  }
}

class FilmShare extends ValueNotifier<double> {
  FilmShare() : super(0);
  bool _gone = false;

  void clear() {
    if (!_gone) value = 0;
  }

  @override
  void dispose() {
    _gone = true;
    super.dispose();
  }
}

class CouchStage extends StatefulWidget {
  const CouchStage({required this.child, super.key});
  final Widget child;

  static CouchStageState? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_StageScope>()?.stage;

  static CouchGlow? glowOf(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_StageScope>()?.stage.glow;

  static FilmShare? filmOf(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_StageScope>()?.stage.film;

  @override
  State<CouchStage> createState() => CouchStageState();
}

class CouchStageState extends State<CouchStage>
    with SingleTickerProviderStateMixin {
  final glow = CouchGlow();
  final film = FilmShare();
  late final StreamSubscription<void> _watch;
  late final AnimationController _change = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 620),
  )..addListener(() => glow.amount = Curves.easeInOut.transform(_change.value));

  RenderBox? get room => context.findRenderObject() as RenderBox?;

  @override
  void initState() {
    super.initState();
    Heading.begin();
    _watch = glow._changed.stream.listen((_) {
      if (!mounted) return;
      if (glow.before == null || MediaQuery.disableAnimationsOf(context)) {
        glow.amount = 1;
      } else {
        unawaited(_change.forward(from: 0));
      }
    });
  }

  @override
  void dispose() {
    Heading.end();
    unawaited(_watch.cancel());
    _change.dispose();
    film.dispose();
    glow.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _StageScope(this, child: widget.child);
}

class _StageScope extends InheritedWidget {
  const _StageScope(this.stage, {required super.child});
  final CouchStageState stage;

  @override
  bool updateShouldNotify(_StageScope old) => old.stage != stage;
}

class CouchSky extends StatelessWidget {
  const CouchSky({this.veil = 0, super.key});
  final double veil;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final glow = CouchStage.of(context)?.glow;
    if (glow == null || !tones.isDark) return ColoredBox(color: tones.canvas);
    final paint = RepaintBoundary(
      child: CustomPaint(
        size: Size.infinite,
        painter: _SkyPainter(glow, tones.canvas),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        paint,
        AnimatedOpacity(
          opacity: veil,
          duration: MediaQuery.disableAnimationsOf(context)
              ? Duration.zero
              : const Duration(milliseconds: 420),
          child: ColoredBox(color: tones.canvas),
        ),
      ],
    );
  }
}

class _SkyPainter extends CustomPainter {
  _SkyPainter(this.glow, this.canvasColor) : super(repaint: glow);
  final CouchGlow glow;
  final Color canvasColor;

  @override
  void paint(Canvas canvas, Size size) {
    final frame = Offset.zero & size;
    void draw(ui.Image picture, double strength) => canvas.drawImageRect(
      picture,
      Offset.zero & Size(picture.width.toDouble(), picture.height.toDouble()),
      frame,
      Paint()
        ..filterQuality = FilterQuality.low
        ..color = Color.fromRGBO(0, 0, 0, strength),
    );
    final now = glow.now, before = glow.before;
    if (now == null || before == null && glow.amount < 1) {
      canvas.drawRect(frame, Paint()..color = canvasColor);
    }
    if (before != null && glow.amount < 1) draw(before, 1);
    if (now != null) draw(now, glow.amount);
  }

  @override
  bool shouldRepaint(_SkyPainter old) =>
      old.glow != glow || old.canvasColor != canvasColor;
}

class GlowSource {
  const GlowSource(this.colors, [this.cover]);
  factory GlowSource.cloth(Color ground) {
    final color = HSLColor.fromColor(ground);
    return GlowSource(CoverColors(color, color));
  }
  final CoverColors colors;
  final ui.Image? cover;

  void dispose() => cover?.dispose();
}
