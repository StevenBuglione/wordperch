import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/book_privacy.dart';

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
    if (!widget.store.api.isDisplay) update(initial: true);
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
        } catch (e) {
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
    } catch (e) {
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
              title: const Text('Keep this book private'),
              value: current.blocked,
              onChanged: busy || confirm
                  ? null
                  : (blocked) {
                      if (blocked) {
                        update();
                      } else {
                        setState(() => confirm = true);
                      }
                    },
              subtitle: Text(
                confirm
                    ? 'Allow personal AI for this book again? Nothing is sent by changing this setting.'
                    : current.blocked
                    ? 'Only sources and models on this server are available for this book on your profile.'
                    : 'Turn on to block personal AI for this book across your devices.',
              ),
            ),
            if (confirm)
              Wrap(
                spacing: 10,
                children: [
                  OutlinedButton(
                    autofocus: true,
                    onPressed: () => setState(() => confirm = false),
                    child: const Text('Cancel'),
                  ),
                  OutlinedButton(
                    onPressed: update,
                    child: const Text('Use usual settings'),
                  ),
                ],
              ),
          ] else if (!busy && !profileChanged)
            TextButton(onPressed: update, child: const Text('Check privacy')),
          if (busy || message != null)
            Semantics(
              liveRegion: true,
              child: Text(busy ? 'Checking privacy…' : message!),
            ),
        ],
      ),
    );
  }
}
