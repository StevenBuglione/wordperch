import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' show FolderFile, FolderUpload;
import '../../data/book_picker.dart'
    if (dart.library.js_interop) '../../data/web_book_picker.dart';
import '../../domain/server_backups.dart' show fileSize;
import '../i18n/language.dart';
import '../server/list_action.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'phone_style.dart';
import 'pick_one.dart';

class WaitingFiles extends StatelessWidget {
  const WaitingFiles(this.api, this.libraries, {super.key});
  final Api api;
  final Map<String, String> libraries;

  @override
  Widget build(BuildContext context) => FreshScope(
    child: PhoneOwnerStyle(
      child: PhoneSettingsPage(
        context.words.ownerLibraryWaiting,
        pictured: true,
        [_Waiting(api, libraries)],
      ),
    ),
  );
}

class _Waiting extends StatefulWidget {
  const _Waiting(this.api, this.libraries);
  final Api api;
  final Map<String, String> libraries;

  @override
  State<_Waiting> createState() => _WaitingState();
}

class _WaitingState extends State<_Waiting> with KeepsFresh<_Waiting> {
  List<FolderUpload>? _files;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);
  bool _busy = false;
  void Function()? _stop;

  ApiCalls get _api => ApiCalls(widget.api);

  @override
  void initState() {
    super.initState();
    unawaited(look());
    _stop = watchBooks(_receive, _failed);
  }

  @override
  void dispose() {
    _stop?.call();
    super.dispose();
  }

  void _failed(Object error) {
    if (mounted) toast(context, humanError(error));
  }

  @override
  Future<void> look() async {
    try {
      final files = await _api.folderInbox();
      if (!mounted) return;
      setState(() {
        _files = files;
        _failureSaid = null;
      });
    } on Object catch (e) {
      if (mounted && _files == null) {
        setState(() => _failureSaid = (_) => humanError(e));
      }
    }
  }

  Future<void> _receive(String name, Uint8List bytes) async {
    if (!mounted || ModalRoute.of(context)?.isCurrent == false) return;
    await _api.folderUpload(name_: name, bytes: bytes);
    await look();
  }

  Future<void> _during(Future<void> Function() work) async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      await work();
    } on Object catch (e) {
      _failed(e);
    }
    if (mounted) setState(() => _busy = false);
  }

  Future<void> _add(FolderUpload file) async {
    final id = await pickOne(
      context,
      (w) => w.ownerLibraryAddTo(file.name_),
      widget.libraries,
    );
    if (id == null || !mounted) return;
    await _during(() async {
      await _api.folderFile(
        id: id,
        body: FolderFile(name_: file.name_, stamp: file.stamp),
      );
      await _api.folderScan(id: id);
    });
    await look();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final files = _files;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsGroup(footer: w.ownerLibraryChooseNote, [
          ListAction(
            w.ownerLibraryChoose,
            Icons.upload_file,
            _busy
                ? null
                : () => unawaited(_during(() => chooseBooks(_receive))),
          ),
        ]),
        if (_failure case final failure?)
          Notice(failure, retry: look)
        else if (files == null)
          const Center(child: CircularProgressIndicator.adaptive())
        else
          SettingsGroup(indent: 20, [
            if (files.isEmpty) SettingsLine(w.ownerLibraryNoneWaiting),
            for (final file in files)
              SettingsLine(
                file.name_,
                detail: w.figures(fileSize(file.bytes)),
                open: _busy ? null : () => unawaited(_add(file)),
              ),
          ]),
      ],
    );
  }
}
