import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../data/setup_books.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../perch/look.dart';
import '../phone_sign_in.dart';
import '../settings/phone_rows.dart';
import 'problem.dart';
import 'step_page.dart';

enum _Books { choose, folders, kavita, found }

class BooksStep extends StatefulWidget {
  const BooksStep(
    this.session, {
    required this.next,
    required this.later,
    required this.back,
    super.key,
  });
  final SetupSession session;
  final VoidCallback next, later, back;
  @override
  State<BooksStep> createState() => _BooksStepState();
}

class _BooksStepState extends State<BooksStep> {
  late final books = SetupBooks(widget.session.api);
  final address = TextEditingController(), key = TextEditingController();
  _Books view = _Books.choose;
  List<String> folders = const [];
  BooksFound? found;
  Object? failure;
  (int, int)? sending;
  bool busy = false;

  @override
  void dispose() {
    address.dispose();
    key.dispose();
    super.dispose();
  }

  void show(_Books next) => setState(() {
    view = next;
    failure = null;
  });

  Future<void> run(Future<void> Function() step) async {
    if (busy) return;
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      failure = null;
    });
    try {
      await step();
    } on Object catch (error) {
      if (mounted) setState(() => failure = error);
    } finally {
      if (mounted) {
        setState(() {
          busy = false;
          sending = null;
        });
      }
    }
  }

  void reveal(BooksFound result) => setState(() {
    found = result;
    view = _Books.found;
    failure = result.refused;
  });

  Future<void> addFiles() => run(() async {
    final result = await books.addFiles(
      progress: (done, total) {
        if (mounted) setState(() => sending = (done + 1, total));
      },
    );
    if (result != null && mounted) reveal(result);
  });

  Future<void> listFolders() => run(() async {
    final result = await books.folders();
    if (!mounted) return;
    setState(() {
      folders = result;
      view = _Books.folders;
    });
  });

  Future<void> useFolder(String folder) => run(() async {
    final result = await books.useFolder(folder);
    if (mounted) reveal(result);
  });

  Future<void> chooseKavita() => run(() async {
    final ready = await addPartById(context, widget.session.api, kavitaPlugin);
    if (ready && mounted) show(_Books.kavita);
  });

  Future<void> connect() => run(() async {
    final session = widget.session;
    await session.connect(address.text, key.text);
    if (!mounted) return;
    session.requireSuccess();
    key.clear();
    final result = session.found;
    reveal(
      BooksFound(result?['books'] as int? ?? 0, [
        for (final title in result?['titles'] as List? ?? const [])
          title.toString(),
      ]),
    );
  });

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final trouble = widget.session.keyMissing ?? failure;
    final problem = trouble == null ? null : setupProblem(w, trouble);
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && !busy) goBack();
      },
      child: switch (view) {
        _Books.choose => _choose(w, problem),
        _Books.folders => _folders(w, problem),
        _Books.kavita => _kavita(context, w, problem),
        _Books.found => _found(w, problem),
      },
    );
  }

  void goBack() => view == _Books.choose || view == _Books.found
      ? widget.back()
      : show(_Books.choose);

  Widget _choose(ReaderStrings w, String? problem) => SetupStepPage(
    title: w.setupPhoneBooks,
    about: w.setupPhoneBooksAbout,
    back: widget.back,
    busy: busy,
    problem: problem,
    primary: sending == null
        ? null
        : w.setupPhoneSending(sending!.$1, sending!.$2),
    secondary: w.setupPhoneLater,
    onSecondary: widget.later,
    children: [
      PhoneGroup([
        PhoneRow(
          w.setupPhoneBooksDevice,
          subtitle: w.setupPhoneBooksDeviceNote,
          leading: const PreferenceIcon('reading', Icons.upload_file),
          onTap: busy ? null : addFiles,
        ),
        PhoneRow(
          w.setupPhoneBooksFolder,
          subtitle: w.setupPhoneBooksFolderNote,
          leading: const PreferenceIcon('identity', Icons.folder_outlined),
          onTap: busy ? null : listFolders,
        ),
        PhoneRow(
          w.setupPhoneBooksKavita,
          subtitle: w.setupPhoneBooksKavitaNote,
          leading: const PreferenceIcon('connections', Icons.link),
          onTap: busy ? null : chooseKavita,
        ),
      ], indent: 64),
    ],
  );

  Widget _folders(ReaderStrings w, String? problem) => SetupStepPage(
    title: w.setupPhoneFolder,
    about: folders.isEmpty ? w.setupPhoneFolderNone : w.setupPhoneFolderAbout,
    back: goBack,
    busy: busy,
    problem: problem,
    primary: folders.isEmpty || busy ? w.setupCheckAgain : null,
    onPrimary: listFolders,
    secondary: w.setupPhoneLater,
    onSecondary: widget.later,
    children: [
      if (folders.isNotEmpty)
        PhoneGroup([
          for (final folder in folders)
            PhoneRow(folder, onTap: busy ? null : () => useFolder(folder)),
        ]),
    ],
  );

  Widget _kavita(BuildContext context, ReaderStrings w, String? problem) =>
      SetupStepPage(
        title: w.setupPhoneBooksKavita,
        about: w.setupPhoneKavitaAbout,
        back: goBack,
        busy: busy,
        problem: problem,
        primary: w.setupContinue,
        onPrimary: address.text.trim().isEmpty || key.text.trim().isEmpty
            ? null
            : connect,
        secondary: w.setupPhoneLater,
        onSecondary: widget.later,
        children: [
          PhoneGroup([
            FieldName(
              w.setupKavitaAddress,
              TextField(
                controller: address,
                enabled: !busy,
                autocorrect: false,
                keyboardType: TextInputType.url,
                textInputAction: TextInputAction.next,
                decoration: phoneCredential(context, w.setupKavitaAddress),
                onChanged: (_) => setState(() => failure = null),
              ),
            ),
            FieldName(
              w.setupPhoneKavitaKey,
              TextField(
                controller: key,
                enabled: !busy,
                obscureText: true,
                autocorrect: false,
                enableSuggestions: false,
                textInputAction: TextInputAction.go,
                decoration: phoneCredential(context, w.setupPhoneKavitaKey),
                onChanged: (_) => setState(() => failure = null),
                onSubmitted: (_) => connect(),
              ),
            ),
          ], footer: w.setupKavitaKeyHelp),
        ],
      );

  Widget _found(ReaderStrings w, String? problem) {
    final books = found!;
    final more = books.count - books.titles.length;
    return SetupStepPage(
      title: books.count == 0
          ? w.setupPhoneFoundNone
          : w.setupPhoneFound(books.count, books.count),
      about: books.count == 0
          ? w.setupPhoneFoundNoneAbout
          : w.setupPhoneFoundAbout,
      problem: problem,
      primary: w.setupContinue,
      onPrimary: widget.next,
      secondary: w.setupPhoneMoreBooks,
      onSecondary: () => show(_Books.choose),
      children: [
        if (books.titles.isNotEmpty)
          PhoneGroup(
            [
              for (final title in books.titles)
                PhoneRow(
                  title,
                  leading: const WpGlyph(Icons.menu_book_outlined, size: 22),
                ),
            ],
            indent: 56,
            footer: more > 0 ? w.setupPhoneMore(more, more) : null,
          ),
      ],
    );
  }
}
