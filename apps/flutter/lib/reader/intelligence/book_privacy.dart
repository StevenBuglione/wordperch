import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/book_privacy.dart';
import '../../ui/adaptive.dart';
import '../../ui/menu_note.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

class BookPrivacySwitch extends StatefulWidget {
  const BookPrivacySwitch(this.store, {this.grouped = false, super.key});
  final BookPrivacy store;
  final bool grouped;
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

  Widget _toggle(
    BuildContext context,
    PrivacyState current, {
    required bool phone,
  }) {
    final w = context.words;
    final note = confirm
        ? w.optionsPrivacyConfirm
        : current.blocked
        ? w.optionsPrivacyOnNote
        : w.optionsPrivacyOffNote;
    void choose(bool blocked) {
      if (blocked) {
        unawaited(update());
      } else {
        setState(() => confirm = true);
      }
    }

    final change = busy || confirm ? null : choose;
    if (phone && !widget.grouped) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PhoneToggle(w.libraryMenuKeepPrivate, current.blocked, change),
          MenuNote(note),
        ],
      );
    }
    return phone
        ? PhoneToggle(
            w.optionsPrivacyKeepPrivate,
            current.blocked,
            change,
            subtitle: note,
          )
        : SwitchListTile(
            title: Text(w.optionsPrivacyKeepPrivate),
            value: current.blocked,
            onChanged: change,
            subtitle: Text(note),
          );
  }

  @override
  Widget build(BuildContext context) {
    if (widget.store.api.isDisplay) return const SizedBox.shrink();
    final current = policy;
    final phone = displayOf(context).mobile;
    Widget aside(Widget child) => phone
        ? Padding(
            padding: EdgeInsets.fromLTRB(20, current == null ? 14 : 0, 20, 14),
            child: child,
          )
        : child;
    final choice = Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (current != null) ...[
            _toggle(context, current, phone: phone),
            if (confirm)
              aside(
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
              ),
          ] else if (!busy && !profileChanged)
            TextButton(
              onPressed: update,
              child: Text(context.words.optionsPrivacyCheck),
            ),
          if (busy || message != null)
            Semantics(
              liveRegion: true,
              child: aside(
                Text(busy ? context.words.optionsPrivacyChecking : message!),
              ),
            ),
        ],
      ),
    );
    return phone && widget.grouped ? PhoneGroup([choice]) : choice;
  }
}
