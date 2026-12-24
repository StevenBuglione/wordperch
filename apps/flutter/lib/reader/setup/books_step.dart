import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../data/setup_steps.dart';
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
  late final work = BooksWork(widget.session);
  final address = TextEditingController(), key = TextEditingController();
  _Books view = _Books.choose;
  bool get busy => work.busy;

  @override
  void dispose() {
    work.dispose();
    address.dispose();
    key.dispose();
    super.dispose();
  }

  void show(_Books next) {
    work.forget();
    turn(next);
  }

  void turn(_Books next) => setState(() => view = next);

  Future<void> proceed(_Books next, Future<bool> Function() step) async {
    if (busy) return;
    FocusScope.of(context).unfocus();
    if (await step() && mounted) turn(next);
  }

  Future<void> addFiles() => proceed(_Books.found, work.addFiles);

  Future<void> listFolders() => proceed(_Books.folders, work.listFolders);

  Future<void> useFolder(String folder) =>
      proceed(_Books.found, () => work.useFolder(folder));

  Future<void> chooseKavita() async {
    var ready = false;
    await proceed(
      _Books.kavita,
      () async =>
          await work.run(() async {
            ready = await addPartById(
              context,
              widget.session.api,
              kavitaPlugin,
            );
          }) &&
          ready,
    );
  }

  Future<void> connect() => proceed(_Books.found, () async {
    final linked = await work.connect(address.text, key.text);
    if (linked && mounted) key.clear();
    return linked;
  });

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: work,
    builder: (context, _) => _step(context),
  );

  Widget _step(BuildContext context) {
    final w = context.words;
    final trouble = widget.session.keyMissing ?? work.failure;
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
    primary: switch (work.sending) {
      (final done, final total) => w.setupPhoneSending(done, total),
      null => null,
    },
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
    about: work.folders.isEmpty
        ? w.setupPhoneFolderNone
        : w.setupPhoneFolderAbout,
    back: goBack,
    busy: busy,
    problem: problem,
    primary: work.folders.isEmpty || busy ? w.setupCheckAgain : null,
    onPrimary: listFolders,
    secondary: w.setupPhoneLater,
    onSecondary: widget.later,
    children: [
      if (work.folders.isNotEmpty)
        PhoneGroup([
          for (final folder in work.folders)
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
                onChanged: (_) => work.forget(),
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
                onChanged: (_) => work.forget(),
                onSubmitted: (_) => connect(),
              ),
            ),
          ], footer: w.setupKavitaKeyHelp),
        ],
      );

  Widget _found(ReaderStrings w, String? problem) {
    final books = work.found!;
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
