import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/menu.dart';
import '../../../ui/couch/press.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';
import '../../search/results_model.dart';

String? findLabel(ReaderStrings words, Scope scope) => switch (scope) {
  Scope.books => words.tvFindBook,
  Scope.series => words.tvFindSeries,
  Scope.authors => words.tvFindAuthor,
  _ => null,
};

class FindEntry extends StatelessWidget {
  const FindEntry(this.scope, this.find, {super.key});
  final Scope scope;
  final ValueChanged<Scope> find;

  static const _tall = 58.0;

  @override
  Widget build(BuildContext context) {
    final label = findLabel(context.words, scope)!;
    return CouchBand(
      child: Align(
        alignment: AlignmentDirectional.topStart,
        child: Padding(
          padding: const EdgeInsetsDirectional.only(
            start: 58,
            top: CouchLabel.top + (CouchLabel.height - _tall) / 2,
          ),
          child: CouchPress(
            label,
            () => find(scope),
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
