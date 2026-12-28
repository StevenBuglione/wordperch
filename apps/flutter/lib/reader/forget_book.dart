import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoSearchTextField;
import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/hint_ink.dart';
import '../ui/worded_end.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/item.dart';
import 'settings/route.dart';

class ForgetBook extends StatefulWidget {
  const ForgetBook(this.session, {super.key});
  final LibrarySession session;
  @override
  State<ForgetBook> createState() => _ForgetBook();
}

class _ForgetBook extends State<ForgetBook> {
  String query = '';
  Future<List<CatalogBook>> load() async =>
      (await widget.session.catalog.page(status: 'reading')).books;
  @override
  Widget build(BuildContext context) => AccountPanel<List<CatalogBook>>.list(
    context.words.settingsForgetBook,
    load,
    (context, books, update, refresh) {
      final visible = books.where(
        (book) =>
            book.title.toLowerCase().contains(query) ||
            (book.author ?? '').toLowerCase().contains(query),
      );
      final w = context.words;
      final phone = displayOf(context).mobile;
      final tone = Tones.of(context);
      void filter(String s) => setState(() => query = s.trim().toLowerCase());
      return AccountList(
        refresh,
        padding: accountInsets(context),
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        children: [
          if (phone) ...[
            MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.4,
              child: CupertinoSearchTextField(
                placeholder: stacksRows(context)
                    ? w.notesFindBook
                    : w.settingsFindStartedBook,
                style: type(20, color: tone.ink, tracking: -.25),
                placeholderStyle: type(
                  20,
                  color: hintInk(context),
                  tracking: -.25,
                ),
                padding: const EdgeInsets.symmetric(
                  vertical: 12,
                  horizontal: 6,
                ),
                prefixInsets: const EdgeInsetsDirectional.only(start: 16),
                suffixInsets: const EdgeInsetsDirectional.only(end: 12),
                backgroundColor: preferenceSurface(context),
                borderRadius: BorderRadius.circular(26),
                itemColor: tone.secondary,
                onChanged: filter,
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 12, 18, 26),
              child: text(
                w.settingsForgetIntro,
                17.5,
                color: muted,
                tracking: -.18,
                phone: PhoneText.body,
              ),
            ),
          ] else ...[
            Text(w.settingsForgetIntro),
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 20),
              child: TextField(
                decoration: InputDecoration(
                  labelText: w.settingsFindStartedBook,
                ),
                onChanged: filter,
              ),
            ),
          ],
          AccountGroup(w.settingsInProgress, [
            if (visible.isEmpty)
              SettingsItem(
                query.isEmpty
                    ? w.settingsNoStartedBooks
                    : w.settingsNoMatchingBooks,
              ),
            for (final book in visible)
              SettingsItem(
                book.title,
                detail: book.author,
                onTap: () async {
                  if (!await confirmChange(
                        context,
                        (w) => w.settingsForgetTitle(book.title),
                        (w) => w.settingsForgetBody,
                        (w) => w.settingsForget,
                      ) ||
                      !mounted) {
                    return;
                  }
                  await update(() async {
                    await widget.session.api.call(
                      Operation.readerForgetBook,
                      path: {'id': book.id},
                    );
                    widget.session.refresh();
                    return books.where((b) => b.id != book.id).toList();
                  });
                },
              ),
          ]),
        ],
      );
    },
  );
}
