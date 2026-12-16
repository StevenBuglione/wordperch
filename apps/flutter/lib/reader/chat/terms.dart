import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/free_models.dart';
import '../../ui/scan_code.dart';

Future<bool> reviewTerms(
  BuildContext context,
  FreeModels store, {
  bool fromSettings = false,
}) async {
  final accepted = await store.approved();
  if (!context.mounted ||
      !fromSettings && ModalRoute.isCurrentOf(context) == false) {
    return false;
  }
  if (accepted && fromSettings && !store.api.isDisplay) {
    return await showDialog<bool>(
          context: context,
          builder: (c) => AlertDialog(
            title: const Text('Free models on OpenRouter'),
            content: const Text(
              'You’ve already reviewed this choice. You can return to your TV.',
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(c, true),
                child: const Text('Done'),
              ),
            ],
          ),
        ) ??
        false;
  }
  if (accepted) return true;
  return await showDialog<bool>(
        context: context,
        builder: (c) => _Notice(store),
      ) ??
      false;
}

class _Notice extends StatefulWidget {
  const _Notice(this.store);
  final FreeModels store;
  @override
  State<_Notice> createState() => _NoticeState();
}

class _NoticeState extends State<_Notice> {
  bool saving = false, failed = false;
  Timer? poll;
  @override
  void initState() {
    super.initState();
    if (widget.store.api.isDisplay) waitForPhone();
  }

  void waitForPhone() {
    poll = Timer(const Duration(seconds: 3), () async {
      final agreed = await widget.store.approved();
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      if (agreed) {
        Navigator.pop(context, true);
      } else {
        waitForPhone();
      }
    });
  }

  @override
  void dispose() {
    poll?.cancel();
    super.dispose();
  }

  Future<void> accept() async {
    if (saving) return;
    setState(() {
      saving = true;
      failed = false;
    });
    try {
      await widget.store.accept();
      if (mounted && ModalRoute.of(context)?.isCurrent == true) {
        Navigator.pop(context, true);
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          saving = false;
          failed = true;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = widget.store.api.isDisplay;
    return AlertDialog(
      scrollable: true,
      title: const Text('Before you use a free model'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 14,
        children: [
          const Text(
            'Free through OpenRouter. Nothing is charged to you. It answers one request at a time, so an answer may wait its turn.',
          ),
          const Text(
            'The free model’s provider may keep the passages, notes and questions WordPerch sends, and use them to improve its service. Don’t use it for anything you’d keep private.',
          ),
          const Text(
            'This agreement applies to all your devices. You can withdraw it in Settings.',
          ),
          if (failed)
            const Text(
              'Couldn’t save that. Check your connection and try again.',
            ),
          if (tv) ...[
            const Text(
              'Scan with your phone to agree there. Nothing to type here.',
            ),
            Center(
              child: ScanCode(
                widget.store.link.toString(),
                'Code to scan with your phone’s camera',
                side: 260,
              ),
            ),
          ],
        ],
      ),
      actions: [
        TextButton(
          autofocus: true,
          onPressed: saving ? null : () => Navigator.pop(context, false),
          child: const Text('Not now'),
        ),
        if (!tv)
          FilledButton(
            onPressed: saving ? null : accept,
            child: Text(saving ? 'Saving…' : 'Use free models'),
          ),
      ],
    );
  }
}
