import 'package:material_ui/material_ui.dart';

import '../domain/page_theme.dart';
import '../kit.dart';
import 'display_options.dart';
import 'reading_session.dart';

class PassageShade extends StatelessWidget {
  const PassageShade(this.r, {required this.shown, super.key});
  final ReadingSession r;
  final bool shown;

  static const deepest = .34;
  static const _stops = [
    (0.0, 0.0),
    (.1, .3),
    (.22, 1.0),
    (.5, 1.0),
    (.62, .3),
    (.72, 0.0),
  ];

  @override
  Widget build(BuildContext context) {
    final page = PageTone.from(context, r.look);
    if (page.light || page.theme != PageTheme.perch) {
      return const SizedBox.shrink();
    }
    return IgnorePointer(
      child: AnimatedOpacity(
        opacity: shown ? 1 : 0,
        duration: motion(context, 250),
        child: DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              stops: [for (final (at, _) in _stops) at],
              colors: [
                for (final (_, depth) in _stops)
                  Colors.black.withValues(alpha: deepest * depth),
              ],
            ),
          ),
          child: const SizedBox.expand(),
        ),
      ),
    );
  }
}
