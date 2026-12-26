import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/free_spot.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import 'look.dart';

class HoldHint extends StatefulWidget {
  const HoldHint(this.session, {required this.child, super.key});
  final LibrarySession session;
  final Widget child;

  static void learned(BuildContext context) =>
      StyleScope.of(context)?.settings.learnHold();

  @override
  State<HoldHint> createState() => _HoldHintState();
}

class _HoldHintState extends State<HoldHint> {
  static const _rests = Duration(milliseconds: 1100);
  Timer? _wait;
  OverlayEntry? _shown;
  bool _up = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final up = Standing.of(context);
    if (up == _up) return;
    _up = up;
    _clear();
    if (up && StyleScope.of(context)?.settings.holdLearned == false) {
      _wait = Timer(_rests, _show);
    }
  }

  void _show() {
    final style = StyleScope.of(context);
    if (!mounted || style == null || style.settings.holdLearned) return;
    if (ModalRoute.isCurrentOf(context) == false) return;
    if (widget.session.offline) return;
    final said = context.words.tvHoldForMore, at = _free(said);
    if (at == null) return;
    final themes = InheritedTheme.capture(
      from: context,
      to: Navigator.of(context).context,
    );
    final shown = OverlayEntry(
      builder: (_) => Positioned(
        left: at.dx,
        top: at.dy,
        child: IgnorePointer(child: themes.wrap(_Line(said))),
      ),
    );
    _shown = shown;
    Overlay.of(context).insert(shown);
    style.settings.hintHold();
  }

  Offset? _free(String said) {
    final card = context.findRenderObject();
    final screen = Overlay.of(context).context.findRenderObject();
    if (card is! RenderBox || screen is! RenderBox) return null;
    final words = TextPainter(
      text: TextSpan(text: said, style: _Line.style),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
    )..layout();
    final size = _Line.around.inflateSize(words.size);
    words.dispose();
    return FreeSpot.find(
      context,
      size,
      lit: MatrixUtils.transformRect(
        card.getTransformTo(screen),
        Offset.zero & card.size,
      ),
      safe: const EdgeInsets.symmetric(
        horizontal: CouchSize.edge,
        vertical: CouchSize.space,
      ),
    );
  }

  void _clear() {
    _wait?.cancel();
    _wait = null;
    final shown = _shown;
    _shown = null;
    if (shown == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      shown
        ..remove()
        ..dispose();
    });
  }

  @override
  void dispose() {
    _clear();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class _Line extends StatelessWidget {
  const _Line(this.said);
  final String said;

  static const around = EdgeInsets.symmetric(horizontal: 36, vertical: 20);
  static final style = type(CouchSize.title, weight: FontWeight.w600);

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: Material(
      type: MaterialType.transparency,
      child: FlatGlass(
        true,
        child: CouchGlass(
          radius: 40,
          child: Padding(
            padding: around,
            child: text(said, CouchSize.title, weight: FontWeight.w600),
          ),
        ),
      ),
    ),
  );
}
