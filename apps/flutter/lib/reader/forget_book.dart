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
  Widget build(
    BuildContext context,
  ) => AccountPanel<List<CatalogBook>>('Forget a book', load, (
    context,
    books,
    update,
  ) {
    final visible = books.where(
      (book) =>
          book.title.toLowerCase().contains(query) ||
          (book.author ?? '').toLowerCase().contains(query),
    );
    return ListView(
      padding: const EdgeInsets.all(20),
      children: [
        const Text(
          'Forgetting a book removes your place, highlights, notes and questions. Kavita keeps its own progress.',
        ),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 20),
          child: TextField(
            decoration: const InputDecoration(labelText: 'Find a started book'),
            onChanged: (s) => setState(() => query = s.trim().toLowerCase()),
          ),
        ),
        AccountGroup('In progress', [
          if (visible.isEmpty)
            ListTile(
              title: Text(
                query.isEmpty ? 'No books started yet' : 'No matching books',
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
                      'This clears your place, highlights, notes, questions and private summaries. It stops scheduled work for this book. The book stays in your library.',
                      'Forget',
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
  });
}
