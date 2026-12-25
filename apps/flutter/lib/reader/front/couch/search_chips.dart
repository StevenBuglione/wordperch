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

  static const _room = 1250.0, _letter = 16.5, _around = 110.0;

  List<SearchCompletion> _fitting(BuildContext context) {
    final letter = MediaQuery.textScalerOf(context).scale(_letter);
    final shown = <SearchCompletion>[];
    var used = 0.0;
    for (final one in all) {
      used += one.whole.length * letter + _around;
      if (used > _room && shown.isNotEmpty) break;
      shown.add(one);
    }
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
            Text.rich(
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
              style: quiet,
            ),
          ],
        ),
      ),
    );
  }
}
