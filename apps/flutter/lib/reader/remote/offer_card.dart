import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class OfferCard extends StatelessWidget {
  const OfferCard(
    this.icon,
    this.name,
    this.line,
    this.run,
    this.putOff, {
    super.key,
  });
  final IconData icon;
  final String name, line;
  final VoidCallback run, putOff;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final quiet = GlassSurface.quiet(context, tones.coverCaption);
    return GlassSurface(
      radius: UiCorner.group,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 64),
        child: Row(
          children: [
            Expanded(
              child: Press(
                '$name. $line',
                () {
                  Haptics.open();
                  run();
                },
                Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(16, 10, 8, 10),
                  child: Row(
                    spacing: 14,
                    children: [
                      WpGlyph(icon, size: 26, color: tones.ink),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              name,
                              maxLines: 2,
                              style: type(
                                17,
                                weight: FontWeight.w600,
                                color: tones.ink,
                              ),
                            ),
                            Text(
                              line,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: type(15, color: quiet),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                grow: false,
                radius: UiCorner.group,
              ),
            ),
            Press(
              context.words.withTvNotNow,
              putOff,
              SizedBox.square(
                dimension: 52,
                child: Center(
                  child: WpGlyph(Icons.close, size: 18, color: quiet),
                ),
              ),
              feel: true,
            ),
          ],
        ),
      ),
    );
  }
}
