import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart'
    show FolderEdit, FolderEntry, FolderFile, FolderPatch, FolderUpload;
import '../../data/book_picker.dart'
    if (dart.library.js_interop) '../../data/web_book_picker.dart';
import '../../ui/wp_glyph.dart';
import '../settings/fresh.dart';
import 'common.dart';

Future<String?> chooseFolder(BuildContext c, OwnerSectionState page) async {
  final options = <String>[];
  try {
    options.addAll(
      (await ApiCalls(page.api).adminFolders())
          .where((f) => f.connection == null)
          .map((f) => f.directory),
    );
  } on Object catch (e) {
    if (c.mounted) toast(c, humanError(e));
    return null;
  }
  if (!c.mounted) return null;
  if (options.isEmpty) {
    toast(
      c,
      'Mount a folder under library-files on the server, then try again.',
    );
    return null;
  }
  return showDialog<String>(
    context: c,
    builder: (context) => SimpleDialog(
      title: const Text('Choose a mounted folder'),
      children: [
        for (final option in options)
          SimpleDialogOption(
            onPressed: () => Navigator.pop(context, option),
            child: Text(option),
          ),
      ],
    ),
  );
}

Future<String?> scanFolder(OwnerSectionState page, String id) async {
  String? summary;
  await page.change(() async {
    final result = await ApiCalls(page.api).folderScan(id: id);
    if (!page.mounted) return;
    final updates = [
      '${result.found} found',
      '${result.indexed} indexed',
      if (result.removed > 0) '${result.removed} removed',
      if (result.refused > 0) '${result.refused} could not be opened',
      if (result.remaining > 0) '${result.remaining} queued',
    ];
    summary = updates.join(' · ');
  });
  return summary;
}

class FolderBooks extends StatefulWidget {
  const FolderBooks(this.page, this.id, {super.key});
  final OwnerSectionState page;
  final String id;
  @override
  State<FolderBooks> createState() => _FolderBooksState();
}

class _FolderBooksState extends State<FolderBooks> {
  String? lastScan;
  bool scanning = false;
  Future<void> scan() async {
    if (scanning || widget.page.busy) return;
    setState(() {
      scanning = true;
      lastScan = null;
    });
    try {
      final report = await scanFolder(widget.page, widget.id);
      if (!mounted) return;
      setState(() => lastScan = report);
      if (_books != null) {
        setState(() => _books = null);
        await _show();
      }
    } finally {
      if (mounted) setState(() => scanning = false);
    }
  }

  List<FolderEntry>? _books;
  int _shown = 8;
  String _query = '';
  ApiCalls get _api => ApiCalls(widget.page.api);

  Future<void> _show() async {
    if (_books != null) {
      setState(() {
        _books = null;
        _query = '';
        _shown = 8;
      });
      return;
    }
    try {
      final books = await _api.folderEntries(id: widget.id);
      if (mounted) setState(() => _books = books);
    } on Object catch (error) {
      if (mounted) toast(context, humanError(error));
    }
  }

  Future<void> _edit(FolderEntry book, {bool reset = false}) async {
    FolderEdit? correction;
    final meta = book.metadata;
    if (reset) {
      if (!await confirm(
        context,
        'Restore file metadata?',
        meta.title,
        'Restore',
      )) {
        return;
      }
    } else {
      final form = await ownerForm(context, 'Edit details', [
        OwnerField('title', 'Title', value: meta.title),
        OwnerField(
          'authors',
          'Authors, one per line',
          value: meta.authors.join('\n'),
          multiline: true,
          optional: true,
        ),
        OwnerField(
          'series',
          'Series',
          value: meta.series ?? '',
          optional: true,
        ),
      ], detail: 'Your edits stay in WordPerch. The file stays unchanged.');
      if (form == null) return;
      final series = form['series']?.trim() ?? '';
      correction = FolderEdit(
        title: form['title']!.trim(),
        authors: (form['authors'] ?? '')
            .split('\n')
            .map((a) => a.trim())
            .where((a) => a.isNotEmpty)
            .toList(),
        series: series.isEmpty ? null : series,
      );
    }
    if (!mounted) return;
    await widget.page.change(() async {
      await _api.folderCorrect(
        id: widget.id,
        book: book.id,
        body: FolderPatch(correction: correction),
      );
      if (!mounted) return;
      final books = await _api.folderEntries(id: widget.id);
      if (mounted) setState(() => _books = books);
    });
  }

  @override
  Widget build(BuildContext context) {
    final results = _books
        ?.where(
          (b) => [
            b.metadata.title,
            ...b.metadata.authors,
            b.metadata.series ?? '',
            b.path,
          ].join(' ').toLowerCase().contains(_query),
        )
        .toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        actions([
          TextButton.icon(
            onPressed: scanning ? null : scan,
            icon: const WpGlyph(Icons.refresh),
            label: const Text('Scan now'),
          ),
          TextButton(
            onPressed: _show,
            child: Text(results == null ? 'Edit book details' : 'Hide books'),
          ),
        ]),
        if (scanning || lastScan != null)
          Semantics(
            liveRegion: true,
            child: Text(scanning ? 'Scanning folder…' : lastScan!),
          ),
        if (results != null) ...[
          if (_books!.length > 8)
            TextField(
              decoration: const InputDecoration(
                hintText: 'Find a title or author',
              ),
              onChanged: (s) => setState(() {
                _query = s.trim().toLowerCase();
                _shown = 8;
              }),
            ),
          if (results.isEmpty)
            Text(_books!.isEmpty ? 'No books indexed yet.' : 'No matches.'),
          for (final book in results.take(_shown))
            Semantics(
              container: true,
              child: ListTile(
                title: Text(book.metadata.title),
                subtitle: Text(
                  book.metadata.authors.isEmpty
                      ? book.path
                      : book.metadata.authors.join(', '),
                ),
                onTap: () => _edit(book),
                trailing: IconButton(
                  tooltip: 'Restore file metadata',
                  onPressed: () => _edit(book, reset: true),
                  icon: const WpGlyph(Icons.restore),
                ),
              ),
            ),
          if (results.length > _shown)
            TextButton(
              onPressed: () => setState(() => _shown += 8),
              child: const Text('Show more'),
            ),
        ],
      ],
    );
  }
}

class LibraryInbox extends StatefulWidget {
  const LibraryInbox(this.page, this.destinations, {super.key});
  final OwnerSectionState page;
  final Map<String, String> destinations;
  @override
  State<LibraryInbox> createState() => _LibraryInboxState();
}

class _LibraryInboxState extends State<LibraryInbox>
    with KeepsFresh<LibraryInbox> {
  List<FolderUpload>? _files;
  void Function()? _stop;
  ApiCalls get _api => ApiCalls(widget.page.api);

  @override
  void dispose() {
    _stop?.call();
    super.dispose();
  }

  void _failed(Object error) {
    if (mounted) toast(context, humanError(error));
  }

  Future<void> _reload() async {
    try {
      final files = await _api.folderInbox();
      if (mounted) setState(() => _files = files);
    } on Object catch (error) {
      _failed(error);
    }
  }

  @override
  Future<void> look() async {
    if (_files == null) return;
    try {
      final files = await _api.folderInbox();
      if (mounted && _files != null) setState(() => _files = files);
    } on Object {
      return;
    }
  }

  Future<void> _receive(String name, Uint8List bytes) async {
    if (!mounted ||
        _files == null ||
        ModalRoute.of(context)?.isCurrent == false) {
      return;
    }
    await _api.folderUpload(name_: name, bytes: bytes);
    if (mounted) await _reload();
  }

  Future<void> _toggle() async {
    if (_files != null) {
      _stop?.call();
      _stop = null;
      setState(() => _files = null);
      return;
    }
    await _reload();
    if (mounted && _files != null && _stop == null) {
      setState(() => _stop = watchBooks(_receive, _failed));
    }
  }

  Future<void> _file(FolderUpload f) async {
    final destination = await showDialog<String>(
      context: context,
      builder: (c) => SimpleDialog(
        title: Text('Add ${f.name_} to'),
        children: [
          for (final d in widget.destinations.entries)
            SimpleDialogOption(
              onPressed: () => Navigator.pop(c, d.key),
              child: Text(d.value),
            ),
        ],
      ),
    );
    if (destination == null || !mounted) return;
    final page = widget.page;
    if (await page.change(() async {
          await _api.folderFile(
            id: destination,
            body: FolderFile(name_: f.name_, stamp: f.stamp),
          );
          await _api.folderScan(id: destination);
        }) &&
        mounted) {
      await _reload();
    }
  }

  @override
  Widget build(BuildContext context) => panel([
    actions([
      TextButton.icon(
        onPressed: _toggle,
        icon: const WpGlyph(Icons.inbox),
        label: Text(_files == null ? 'Review inbox' : 'Close inbox'),
      ),
      if (_files != null && FreshScope.of(context) == null)
        IconButton(
          tooltip: 'Refresh inbox',
          onPressed: _reload,
          icon: const WpGlyph(Icons.refresh),
        ),
    ]),
    if (_files case final files?) ...[
      if (!displayOf(context).couch) ...[
        Text(
          _stop == null
              ? 'Choose books, then review each one before adding it to a library.'
              : 'Drop books here or choose files. Review each one before adding it to a library.',
        ),
        TextButton.icon(
          onPressed: () async {
            try {
              await chooseBooks(_receive);
            } on Object catch (error) {
              _failed(error);
            }
          },
          icon: const WpGlyph(Icons.upload_file),
          label: const Text('Choose books'),
        ),
      ],
      if (files.isEmpty) const Text('Your inbox is empty.'),
      for (final f in files)
        ListTile(
          title: Text(f.name_),
          subtitle: Text('${(f.bytes / 1024).ceil()} KB'),
          trailing: const WpGlyph(Icons.chevron_right),
          onTap: () => _file(f),
        ),
    ],
  ]);
}
