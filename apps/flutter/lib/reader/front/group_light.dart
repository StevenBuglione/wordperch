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

  Widget _besideList(Color canvas, Widget light) => DecoratedBox(
    position: DecorationPosition.foreground,
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: AlignmentDirectional.centerStart,
        end: AlignmentDirectional.centerEnd,
        colors: [canvas, canvas.withValues(alpha: 0)],
        stops: const [0, .16],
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
    final pane = SettingsPane.of(context);
    if (pane != null) {
      return LayoutBuilder(
        builder: (context, box) => _lit(
          canvas,
          source,
          PanePlace.around(context, pane, box.maxWidth),
          beside: pane.beside,
        ),
      );
    }
    final edge = PhoneChrome.backgroundOf(context);
    return _lit(canvas, source, edge.copyWith(top: 0));
  }

  Widget _lit(
    Color canvas,
    CoverRef source,
    EdgeInsets edge, {
    bool beside = false,
  }) => Stack(
    fit: StackFit.expand,
    clipBehavior: Clip.none,
    children: [
      Positioned(
        left: -edge.left,
        right: -edge.right,
        top: -edge.top,
        bottom: -edge.bottom,
        child: CoverTinted(session, source, (context, tint) {
          final light = DecoratedBox(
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
          );
          return beside ? _besideList(canvas, light) : light;
        }),
      ),
      child,
    ],
  );
}
