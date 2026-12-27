import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/free_models.dart';
import '../../ui/leave_page.dart';
import '../../ui/scan_code.dart';
import '../i18n/language.dart';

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
            title: Text(context.words.settingsFreeTermsTitle),
            content: Text(
              context.words.clientYouVeAlreadyReviewedThisChoiceYou,
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(c, true),
                child: Text(context.words.commonDone),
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
        leavePage(context, true);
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
      await holdPage(context, widget.store.accept);
      if (mounted && ModalRoute.of(context)?.isCurrent == true) {
        leavePage(context, true);
      }
    } on Object catch (_) {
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
      title: Text(context.words.aiFreeTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 14,
        children: [
          Text(context.words.clientFreeThroughOpenRouterNothingIsChargedTo),
          Text(context.words.aiFreePrivacyNote),
          Text(context.words.clientThisAgreementAppliesToAllYourDevices),
          if (failed) Text(context.words.aiFreeSaveFailed),
          if (tv) ...[
            Text(context.words.aiFreeScan),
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
          child: Text(context.words.studyCompareNotNow),
        ),
        if (!tv)
          FilledButton(
            onPressed: saving ? null : accept,
            child: Text(
              saving
                  ? context.words.commonSaving
                  : context.words.aiUseFreeModels,
            ),
          ),
      ],
    );
  }
}
