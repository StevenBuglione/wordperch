import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../search/result_tiles.dart';

/// A private, read-only scope picker. No note, thread or passage is created.
class ChatBookPicker extends StatefulWidget {
  const ChatBookPicker(this.session, {super.key});
  final LibrarySession session;
  @override
  State<ChatBookPicker> createState() => _ChatBookPicker();
}

class _ChatBookPicker extends State<ChatBookPicker> {
  Timer? debounce;
  late Future<List<CatalogBook>> choices = lookup('');
  String query = '';
  Future<List<CatalogBook>> lookup(String term) async {
    final session = widget.session;
    final books = <CatalogBook>[];
    if (term.isEmpty) {
      final home = await session.home;
      books.addAll([
        ?home.featured,
        ...home.reading,
        ...home.titles,
        ...home.upNext,
      ]);
    } else {
      final hits = await session.browse.search(term);
      books.addAll([?hits.top, ...hits.books]);
    }
    final seen = <String>{};
    return books.where((b) => seen.add(b.id)).toList();
  }

  void load() => setState(() => choices = lookup(query));
  @override
  void dispose() {
    debounce?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Subpage(
      w.notesChooseBook,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 740),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Column(
              children: [
                TextField(
                  decoration: InputDecoration(
                    hintText: w.notesFindBook,
                    prefixIcon: const WpGlyph(Icons.search),
                  ),
                  onChanged: (value) {
                    debounce?.cancel();
                    query = value.trim();
                    debounce = Timer(const Duration(milliseconds: 200), load);
                  },
                ),
                gap(10),
                Expanded(
                  child: Pending(
                    choices,
                    (books) => books.isEmpty
                        ? Notice(w.notesNoBooks)
                        : ListView.separated(
                            itemCount: books.length,
                            separatorBuilder: (_, _) => gap(6),
                            itemBuilder: (context, i) => BookMatch(
                              widget.session,
                              books[i],
                              () => Navigator.pop(context, books[i]),
                            ),
                          ),
                    retry: load,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
