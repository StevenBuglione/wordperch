import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/menu.dart';
import '../../../ui/couch/press.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';

class FindEntry extends StatelessWidget {
  const FindEntry(
    this.label,
    this.find, {
    this.start = 58,
    this.above = CouchLabel.top + (CouchLabel.height - _tall) / 2,
    super.key,
  });
  final String label;
  final VoidCallback find;
  final double start, above;

  static const _tall = 58.0;

  @override
  Widget build(BuildContext context) {
    return CouchBand(
      child: Align(
        alignment: AlignmentDirectional.topStart,
        child: Padding(
          padding: EdgeInsetsDirectional.only(start: start, top: above),
          child: CouchPress(
            label,
            find,
            Builder(
              builder: (context) {
                final ink = Tones.of(
                  context,
                ).ink.withValues(alpha: Standing.of(context) ? 1 : .6);
                return Container(
                  constraints: const BoxConstraints(minHeight: _tall),
                  padding: const EdgeInsets.symmetric(horizontal: 22),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 14,
                    children: [
                      WpGlyph(Icons.search, size: 28, color: ink),
                      text(
                        label,
                        27,
                        weight: FontWeight.w500,
                        tracking: -.3,
                        color: ink,
                        lines: 1,
                      ),
                    ],
                  ),
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}
