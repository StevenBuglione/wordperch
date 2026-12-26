import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../settings/pane.dart';
import 'cover_faces.dart';

class GroupLight extends StatelessWidget {
  const GroupLight(
    this.session,
    this.book, {
    required this.child,
    this.below = false,
    super.key,
  });
  final LibrarySession session;
  final CoverRef? book;
  final bool below;
  final Widget child;

  Widget _sides(BuildContext context, Color canvas, Widget light) =>
      SettingsPane.of(context) == null
      ? light
      : DecoratedBox(
          position: DecorationPosition.foreground,
          decoration: BoxDecoration(
            gradient: LinearGradient(
              colors: [
                canvas,
                canvas.withValues(alpha: 0),
                canvas.withValues(alpha: 0),
                canvas,
              ],
              stops: const [0, .3, .7, 1],
            ),
          ),
          child: light,
        );

  @override
  Widget build(BuildContext context) {
    final canvas = Tones.of(context).canvas;
    final source = book;
    if (source == null ||
        AccessScope.opaque(context) ||
        Tones.of(context) == Tones.contrast) {
      return ColoredBox(color: canvas, child: child);
    }
    final edge = PhoneChrome.backgroundOf(context);
    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        Positioned(
          left: -edge.left,
          right: -edge.right,
          top: 0,
          bottom: -edge.bottom,
          child: CoverTinted(
            session,
            source,
            (context, tint) => _sides(
              context,
              canvas,
              DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      if (below) ...[canvas, canvas],
                      tint,
                      Color.lerp(tint, canvas, .55)!,
                      canvas,
                    ],
                    stops: below
                        ? const [0, .16, .46, .66, .9]
                        : const [0, .34, .72],
                  ),
                ),
              ),
            ),
          ),
        ),
        child,
      ],
    );
  }
}
