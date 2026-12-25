import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import 'look.dart';

class HoldHint extends StatefulWidget {
  const HoldHint({required this.child, super.key});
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
    final said = context.words.tvHoldForMore;
    final themes = InheritedTheme.capture(
      from: context,
      to: Navigator.of(context).context,
    );
    final shown = OverlayEntry(
      builder: (_) => Positioned(
        left: 0,
        right: 0,
        bottom: 62,
        child: IgnorePointer(child: Center(child: themes.wrap(_Line(said)))),
      ),
    );
    _shown = shown;
    Overlay.of(context).insert(shown);
    style.settings.hintHold();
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
            padding: const EdgeInsets.symmetric(horizontal: 36, vertical: 20),
            child: text(said, CouchSize.title, weight: FontWeight.w600),
          ),
        ),
      ),
    ),
  );
}
