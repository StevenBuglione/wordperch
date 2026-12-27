import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart'
    show FolderEdit, FolderEntry, FolderMetadata, FolderScan;
import '../../ui/spoken_barrier.dart';
import '../i18n/language.dart';
import 'common.dart';
import 'pick_one.dart';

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
    toast(c, c.words.ownerLibraryNoFolder);
    return null;
  }
  if (displayOf(c).mobile) {
    return pickOne(c, (w) => w.ownerLibraryWhichFolder, {
      for (final option in options) option: option,
    });
  }
  return showSpokenDialog<String>(
    context: c,
    builder: (context) => SimpleDialog(
      title: Text(context.words.adminFolderChoose),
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

Future<FolderScan?> scanFolder(OwnerSectionState page, String id) async {
  FolderScan? found;
  await page.change(
    () async => found = await ApiCalls(page.api).folderScan(id: id),
  );
  return found;
}

List<String> scanWords(ReaderStrings w, FolderScan found) => [
  w.ownerLibraryFound('${found.found}'),
  if (found.indexed > 0) w.ownerLibraryFresh('${found.indexed}'),
  if (found.removed > 0) w.ownerLibraryGone('${found.removed}'),
  if (found.refused > 0) w.ownerLibraryUnread('${found.refused}'),
  if (found.remaining > 0) w.ownerLibraryLeft('${found.remaining}'),
];

Future<FolderEdit?> askCorrection(
  BuildContext context,
  FolderMetadata meta,
) async {
  final form = await ownerForm(context, (w) => w.ownerLibraryEditTitle, [
    OwnerField('title', (w) => w.pagesHintTitle, value: meta.title),
    OwnerField(
      'authors',
      (w) => w.ownerLibraryAuthors,
      value: meta.authors.join('\n'),
      multiline: true,
      optional: true,
    ),
    OwnerField(
      'series',
      (w) => w.ownerLibrarySeries,
      value: meta.series ?? '',
      optional: true,
    ),
  ], detail: (w) => w.ownerLibraryEditNote);
  if (form == null) return null;
  final series = form['series']?.trim() ?? '';
  return FolderEdit(
    title: form['title']!.trim(),
    authors: [
      for (final author in (form['authors'] ?? '').split('\n'))
        if (author.trim().isNotEmpty) author.trim(),
    ],
    series: series.isEmpty ? null : series,
  );
}

bool bookMatches(FolderEntry book, String query) => [
  book.metadata.title,
  ...book.metadata.authors,
  book.metadata.series ?? '',
  book.path,
].join(' ').toLowerCase().contains(query);
