import 'i18n/language.dart';

import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import 'account_controls.dart';
import 'library_session.dart';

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
  Widget build(BuildContext context) => AccountPanel<List<CatalogBook>>(
    context.words.settingsForgetBook,
    load,
    (context, books, update) {
      final visible = books.where(
        (book) =>
            book.title.toLowerCase().contains(query) ||
            (book.author ?? '').toLowerCase().contains(query),
      );
      return ListView(
        padding: const EdgeInsets.all(20),
        children: [
          Text(context.words.settingsForgetIntro),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 20),
            child: TextField(
              decoration: InputDecoration(
                labelText: context.words.settingsFindStartedBook,
              ),
              onChanged: (s) => setState(() => query = s.trim().toLowerCase()),
            ),
          ),
          AccountGroup(context.words.settingsInProgress, [
            if (visible.isEmpty)
              ListTile(
                title: Text(
                  query.isEmpty
                      ? context.words.settingsNoStartedBooks
                      : context.words.settingsNoMatchingBooks,
                ),
              ),
            for (final book in visible)
              ListTile(
                title: Text(book.title),
                subtitle: book.author == null ? null : Text(book.author!),
                onTap: () async {
                  if (!await confirmChange(
                        context,
                        'Forget ${book.title}?',
                        context.words.settingsForgetBody,
                        context.words.settingsForget,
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
