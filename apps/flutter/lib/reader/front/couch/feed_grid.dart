import 'package:material_ui/material_ui.dart';

import '../../../ui/couch/button.dart';
import '../../../ui/glass_menu.dart';
import '../../i18n/language.dart';

class CouchSort<T> extends StatelessWidget {
  const CouchSort(this.choices, this.now, this.choose, {super.key});
  final Map<T, String> choices;
  final T now;
  final ValueChanged<T> choose;

  @override
  Widget build(BuildContext context) => Builder(
    builder: (button) =>
        CouchButton(context.words.librarySortMenu, Icons.swap_vert, () async {
          final chosen = await showGlassMenu<T>(
            button,
            dismiss: context.words.commonClose,
            width: 420,
            items: [
              for (final MapEntry(:key, :value) in choices.entries)
                GlassMenuItem(key, value, null, checked: key == now),
            ],
          );
          if (chosen != null && button.mounted) choose(chosen);
        }, value: choices[now]),
  );
}

Map<String, String> bookSorts(BuildContext context) {
  final words = context.words;
  return {
    'added': words.libraryNewestFirst,
    'title': words.librarySortTitle,
    'author': words.librarySortAuthor,
  };
}
