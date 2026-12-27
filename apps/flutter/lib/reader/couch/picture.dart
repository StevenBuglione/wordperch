import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../kit.dart';
import '../answers/card.dart';
import '../live/stage/kept.dart' show keptSource;
import 'panes.dart';
import 'rows.dart';

class CouchPicture extends StatelessWidget {
  const CouchPicture({required this.child, required this.width, super.key});
  final Widget child;
  final double width;

  static const _card = 370.0;

  @override
  Widget build(BuildContext context) => ExcludeFocus(
    child: IgnorePointer(
      child: SizedBox(
        width: width,
        child: FittedBox(
          fit: BoxFit.fitWidth,
          child: SizedBox(
            width: _card,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.2,
              child: child,
            ),
          ),
        ),
      ),
    ),
  );
}

void showCouchPicture(BuildContext context, Json picture) => unawaited(
  showGeneralDialog<void>(
    context: context,
    barrierColor: Tones.of(context).canvas,
    transitionDuration: motion(context, 260),
    transitionBuilder: (_, shown, _, child) =>
        FadeTransition(opacity: shown, child: child),
    pageBuilder: (context, _, _) => Material(
      type: MaterialType.transparency,
      child: SafeArea(
        child: Row(
          spacing: 72,
          children: [
            ExcludeSemantics(
              child: CouchPicture(
                width: 940,
                child: PictureCard(picture, null, ask: (_) {}),
              ),
            ),
            Expanded(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (picture['title'] case final String title)
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: ReadStep.inset,
                          vertical: 12,
                        ),
                        child: text(title, CouchText.head, bold: true),
                      ),
                    ReadStep(
                      text(
                        '${picture['plain'] ?? ''}',
                        CouchText.name,
                        height: 1.45,
                      ),
                      first: true,
                    ),
                    if (keptSource(context, picture) case final source
                        when source.isNotEmpty && picture['title'] is String)
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: ReadStep.inset,
                          vertical: 10,
                        ),
                        child: text(source, CouchText.body, color: muted),
                      ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  ),
);
