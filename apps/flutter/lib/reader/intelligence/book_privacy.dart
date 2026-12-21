import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/book_privacy.dart';
import '../i18n/language.dart';

class BookPrivacySwitch extends StatefulWidget {
  const BookPrivacySwitch(this.store, {super.key});
  final BookPrivacy store;
  @override
  State<BookPrivacySwitch> createState() => _BookPrivacySwitchState();
}

class _BookPrivacySwitchState extends State<BookPrivacySwitch> {
  PrivacyState? policy;
  bool busy = false, confirm = false, profileChanged = false;
  String? message;
  @override
  void initState() {
    super.initState();
    if (!widget.store.api.isDisplay) unawaited(update(initial: true));
  }

  bool changed(Object error) =>
      error is ApiFailure && error.code == 'checkpoint_reader_changed';
  Future<void> update({bool initial = false}) async {
    if (busy || profileChanged || widget.store.api.isDisplay) return;
    final previous = policy;
    setState(() {
      confirm = false;
      busy = true;
      message = null;
    });
    var conflict = false;
    try {
      if (previous != null) {
        try {
          policy = await widget.store.toggle(previous);
          return;
        } on Object catch (e) {
          if (changed(e)) rethrow;
          conflict = e is ApiFailure && e.status == 409;
        }
      }
      if (!mounted) return;
      policy = await widget.store.read();
      if (!initial) {
        message = conflict
            ? 'Privacy changed on another device. Showing the latest setting.'
            : 'Checked the current setting on your server.';
      }
    } on Object catch (e) {
      policy = null;
      profileChanged = changed(e);
      message = profileChanged
          ? 'Your profile changed. Reopen WordPerch before editing privacy.'
          : 'Couldn’t verify privacy. Check your connection.';
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (widget.store.api.isDisplay) return const SizedBox.shrink();
    final current = policy;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (current != null) ...[
            SwitchListTile(
              title: Text(context.words.optionsPrivacyKeepPrivate),
              value: current.blocked,
              onChanged: busy || confirm
                  ? null
                  : (blocked) {
                      if (blocked) {
                        unawaited(update());
                      } else {
                        setState(() => confirm = true);
                      }
                    },
              subtitle: Text(
                confirm
                    ? context.words.optionsPrivacyConfirm
                    : current.blocked
                    ? context.words.optionsPrivacyOnNote
                    : context.words.optionsPrivacyOffNote,
              ),
            ),
            if (confirm)
              Wrap(
                spacing: 10,
                children: [
                  OutlinedButton(
                    autofocus: true,
                    onPressed: () => setState(() => confirm = false),
                    child: Text(context.words.commonCancel),
                  ),
                  OutlinedButton(
                    onPressed: update,
                    child: Text(context.words.optionsPrivacyUseUsual),
                  ),
                ],
              ),
          ] else if (!busy && !profileChanged)
            TextButton(
              onPressed: update,
              child: Text(context.words.optionsPrivacyCheck),
            ),
          if (busy || message != null)
            Semantics(
              liveRegion: true,
              child: Text(
                busy ? context.words.optionsPrivacyChecking : message!,
              ),
            ),
        ],
      ),
    );
  }
}
