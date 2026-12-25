import 'package:material_ui/material_ui.dart';

import '../../domain/tidy_up.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../server/list_action.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'library_words.dart';
import 'phone_style.dart';
import 'tidy_words.dart';

class TidyChoicePage extends StatefulWidget {
  const TidyChoicePage(this.suggestion, {super.key});
  final TidySuggestion suggestion;

  @override
  State<TidyChoicePage> createState() => _TidyChoicePageState();
}

class _TidyChoicePageState extends State<TidyChoicePage> {
  TidySuggestion get one => widget.suggestion;
  late String _stays = one.kept.id;

  void _decide(String? stays) =>
      Navigator.pop<TidyDecision>(context, (suggestion: one, stays: stays));

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = one.sides.firstWhere((side) => side.id == _stays).name_;
    return PhoneOwnerStyle(
      child: PhoneSettingsPage(tidyAsk(w, one.about), [
        TidyAside(tidyWhy(w, one)),
        SettingsGroup(title: w.tidyNameToKeep, footer: w.tidyStays, [
          for (final side in one.keptFirst) _side(context, side),
        ]),
        SettingsGroup([
          ListAction(w.tidyJoinAs(name), Icons.check, () => _decide(_stays)),
          ListAction(w.tidyKeepApart, Icons.close, () => _decide(null)),
        ]),
      ]),
    );
  }

  Widget _side(BuildContext context, TidySide side) {
    final chosen = side.id == _stays;
    return MergeSemantics(
      child: Semantics(
        inMutuallyExclusiveGroup: true,
        selected: chosen,
        child: SettingsLine(
          side.name_,
          detail: tidyBooks(
            context.words,
            bookCount(context, side.books),
            side,
          ),
          leading: tidyTile(one.about),
          trailing: SizedBox.square(
            dimension: 22,
            child: chosen
                ? WpGlyph(
                    Icons.check,
                    size: 22,
                    color: Tones.of(context).accent,
                  )
                : null,
          ),
          open: () => setState(() => _stays = side.id),
        ),
      ),
    );
  }
}
