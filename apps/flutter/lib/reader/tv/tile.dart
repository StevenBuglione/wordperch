import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_glyph.dart';
import '../display_options.dart';
import '../i18n/language.dart';

class TvTile extends StatelessWidget {
  const TvTile(
    this.name,
    this.page, {
    required this.chosen,
    required this.choose,
    super.key,
  });
  final String name;
  final PageTone page;
  final bool chosen;
  final VoidCallback choose;

  static const _corner = 22.0;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen ? true : null,
    child: Press(
      name,
      choose,
      Builder(
        builder: (context) {
          final focused = Standing.of(context), tones = Tones.of(context);
          return Column(
            children: [
              Lifted(radius: _corner, child: _sample(context)),
              gap(16),
              text(
                name,
                24,
                lines: 1,
                weight: focused ? FontWeight.w600 : FontWeight.w400,
                color: focused ? tones.ink : tones.secondary,
              ),
            ],
          );
        },
      ),
      look: FocusLook.own,
      radius: _corner,
    ),
  );

  Widget _sample(BuildContext context) {
    final sample = page.palette(context);
    return Container(
      height: 124,
      decoration: BoxDecoration(
        color: sample.background,
        borderRadius: BorderRadius.circular(_corner),
        border: Border.all(color: sample.ink.withValues(alpha: .2), width: 1.5),
      ),
      child: Stack(
        fit: StackFit.expand,
        children: [
          Center(
            child: Text(
              context.words.clientAa,
              textScaler: TextScaler.noScaling,
              style: type(
                46,
                book: page.theme.font != 'inter',
                bold: page.theme.bold,
                color: sample.ink,
                height: 1.1,
              ),
            ),
          ),
          if (chosen)
            PositionedDirectional(
              end: 14,
              top: 12,
              child: WpGlyph(Icons.check, size: 28, color: sample.ink),
            ),
        ],
      ),
    );
  }
}
