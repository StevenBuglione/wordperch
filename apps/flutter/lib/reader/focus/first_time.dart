import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/floating.dart';
import '../i18n/language.dart';
import '../reading_session.dart';

class FirstTime extends StatefulWidget {
  const FirstTime(this.r, {super.key});
  final ReadingSession r;

  @override
  State<FirstTime> createState() => _FirstTimeState();
}

class _FirstTimeState extends State<FirstTime> {
  late bool _waits = !widget.r.look.focusTried;

  @override
  void initState() {
    super.initState();
    widget.r.addListener(_tried);
  }

  @override
  void dispose() {
    widget.r.removeListener(_tried);
    super.dispose();
  }

  void _tried() {
    if (!_waits || !widget.r.playing) return;
    widget.r.look.tryFocus();
    setState(() => _waits = false);
  }

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ListenableBuilder(
      listenable: widget.r.openOver,
      builder: (context, line) => AnimatedOpacity(
        opacity: _waits && !widget.r.openOver.any ? 1 : 0,
        duration: motion(context, 200),
        child: line,
      ),
      child: ExcludeSemantics(
        excluding: !_waits,
        child: MediaQuery.withClampedTextScaling(
          maxScaleFactor: 2,
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: FloatingHere(
              child: text(
                context.words.readerFocusFirstTime,
                15,
                align: TextAlign.center,
                color: Tones.of(context).secondary,
                phone: PhoneText.second,
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
