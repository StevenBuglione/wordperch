import 'package:material_ui/material_ui.dart';

import '../../../domain/search_completions.dart';
import '../../../kit.dart';
import '../../../ui/couch/choices.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';

class SearchChips extends StatelessWidget {
  const SearchChips(this.all, this.choose, {super.key});
  final List<SearchCompletion> all;
  final ValueChanged<String> choose;

  static const _room = 1250.0, _around = 112.0;

  List<SearchCompletion> _fitting(BuildContext context) {
    final measure = TextPainter(
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
      maxLines: 1,
    );
    final style = DefaultTextStyle.of(
      context,
    ).style.merge(type(31, weight: FontWeight.w500));
    final shown = <SearchCompletion>[];
    var used = 0.0;
    for (final one in all) {
      measure
        ..text = TextSpan(text: one.whole, style: style)
        ..layout();
      used += measure.width + _around;
      if (used > _room && shown.isNotEmpty) break;
      shown.add(one);
    }
    measure.dispose();
    return shown;
  }

  @override
  Widget build(BuildContext context) {
    final shown = _fitting(context);
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: CouchChoices(
        memory: 'search-chips',
        names: [for (final one in shown) one.whole],
        open: (i) => choose(shown[i].whole),
        cell: (context, i) => _Chip(shown[i]),
      ),
    );
  }
}

class _Chip extends StatelessWidget {
  const _Chip(this.one);
  final SearchCompletion one;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    final ink = up ? Tones.focused.ink : Tones.of(context).ink;
    final quiet = type(
      31,
      weight: FontWeight.w500,
      color: ink.withValues(alpha: .5),
    );
    return Lifted(
      radius: 32,
      by: 1.05,
      tilt: 0,
      shine: false,
      child: Container(
        constraints: const BoxConstraints(minHeight: 64),
        padding: const EdgeInsets.symmetric(horizontal: 24),
        decoration: BoxDecoration(
          color: up ? Tones.focused.canvas : ink.withValues(alpha: .13),
          borderRadius: BorderRadius.circular(32),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 14,
          children: [
            WpGlyph(Icons.search, size: 28, color: ink),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1100),
              child: Text.rich(
                TextSpan(
                  children: [
                    TextSpan(text: one.before),
                    TextSpan(
                      text: one.typed,
                      style: TextStyle(color: ink),
                    ),
                    TextSpan(text: one.after),
                  ],
                ),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: quiet,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
