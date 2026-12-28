import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' show FolderEntry, FolderPatch;
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../server/settings_list.dart';
import '../settings/form_sheet.dart' show preferenceInput;
import '../settings/heading.dart';
import 'common.dart';
import 'folders.dart';
import 'phone_style.dart';

class LibraryBooks extends StatefulWidget {
  const LibraryBooks(this.api, this.id, {super.key});
  final Api api;
  final String id;

  @override
  State<LibraryBooks> createState() => _LibraryBooksState();
}

class _LibraryBooksState extends State<LibraryBooks> {
  static const _step = 40, _searchable = 8;

  List<FolderEntry>? _books;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);
  String _query = '';
  int _shown = _step;
  bool _busy = false;

  ApiCalls get _api => ApiCalls(widget.api);

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final books = await _api.folderEntries(id: widget.id);
      if (mounted) {
        setState(() {
          _books = books;
          _failureSaid = null;
        });
      }
    } on Object catch (e) {
      if (mounted) setState(() => _failureSaid = (_) => humanError(e));
    }
  }

  Future<void> _edit(FolderEntry book) async {
    final correction = await askCorrection(context, book.metadata);
    if (correction != null) {
      await _send(book, FolderPatch(correction: correction));
    }
  }

  Future<void> _restore(FolderEntry book) async {
    if (await confirm(
      context,
      (w) => w.ownerLibraryFileDetailsTitle,
      (_) => book.metadata.title,
      (w) => w.clientRestore,
    )) {
      await _send(book, const FolderPatch(correction: null));
    }
  }

  Future<void> _send(FolderEntry book, FolderPatch body) async {
    if (_busy || !mounted) return;
    setState(() => _busy = true);
    try {
      await _api.folderCorrect(id: widget.id, book: book.id, body: body);
      await _load();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) => PhoneOwnerStyle(
    child:
        PhoneSettingsPage(context.words.ownerLibraryCorrect, pictured: true, [
          if (_failure case final failure?) Notice(failure, retry: _load),
          if (_books case final books?)
            ..._list(context, books)
          else if (_failure == null)
            const Center(child: CircularProgressIndicator.adaptive()),
        ]),
  );

  List<Widget> _list(BuildContext context, List<FolderEntry> books) {
    final w = context.words;
    final found = [
      for (final book in books)
        if (bookMatches(book, _query)) book,
    ];
    return [
      if (books.length > _searchable) _search(context),
      if (found.isEmpty)
        SettingsGroup([
          SettingsLine(
            books.isEmpty ? w.ownerLibraryNoneYet : w.ownerLibraryNoMatch,
          ),
        ])
      else
        SettingsGroup(indent: 20, [
          for (final book in found.take(_shown)) _line(context, book),
          if (found.length > _shown)
            SettingsLine(
              w.ownerLibraryMore,
              action: true,
              open: () => setState(() => _shown += _step),
            ),
        ]),
    ];
  }

  Widget _search(BuildContext context) => SettingsGroup([
    Padding(
      padding: const EdgeInsets.symmetric(horizontal: 20),
      child: TextField(
        style: type(17, tracking: -.12, color: Tones.of(context).ink),
        decoration: preferenceInput(context, context.words.ownerLibraryFind),
        onChanged: (words) => setState(() {
          _query = words.trim().toLowerCase();
          _shown = _step;
        }),
      ),
    ),
  ]);

  Widget _line(BuildContext context, FolderEntry book) {
    final w = context.words;
    final authors = book.metadata.authors;
    return SettingsLine(
      book.metadata.title,
      detail: authors.isEmpty ? book.path : authors.join(', '),
      open: _busy ? null : () => unawaited(_edit(book)),
      trailing: book.corrected == false
          ? null
          : IconButton(
              tooltip: w.ownerLibraryFileDetails,
              onPressed: _busy ? null : () => unawaited(_restore(book)),
              icon: WpGlyph(Icons.restore, color: Tones.of(context).secondary),
            ),
    );
  }
}
