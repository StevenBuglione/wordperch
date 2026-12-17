import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/personal.dart';
import '../../kit.dart';
import '../library_session.dart';
import '../components.dart';
import 'departure_scan.dart';
import 'device_controller.dart';
import 'device_controls.dart';
export 'departure_scan.dart' show Departure;

Future<bool> reviewOnExit(
  BuildContext context,
  LibrarySession session,
  Departure reason,
) async {
  final accounts = session.api.personal;
  if (session.api.isDisplay ||
      displayOf(context).couch ||
      accounts == null ||
      accounts.sampleOnly) {
    return true;
  }
  final proceed = await showGeneralDialog<bool>(
    context: context,
    barrierColor: Colors.transparent,
    transitionDuration: Duration.zero,
    pageBuilder: (_, first, second) =>
        AccountReview(accounts, session.reader.id, reason),
  );
  return proceed == true && context.mounted && accounts == session.api.personal;
}

class AccountReview extends StatefulWidget {
  const AccountReview(this.accounts, this.reader, this.reason, {super.key});
  final PersonalAccounts accounts;
  final String reader;
  final Departure reason;
  @override
  State<AccountReview> createState() => _AccountReviewState();
}

class _AccountReviewState extends State<AccountReview> {
  List<ReviewItem>? rows;
  ReviewItem? selected;
  DeviceController? controller;
  bool visible = false;
  bool opened = false;
  Timer? reveal;

  @override
  void initState() {
    super.initState();
    reveal = Timer(
      const Duration(milliseconds: 250),
      () => setState(() => visible = true),
    );
    scan();
  }

  Future<void> scan() async {
    final items = await reviewAccounts(
      widget.accounts,
      widget.reader,
      cancelled: () => !mounted,
    );
    if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
    reveal?.cancel();
    if (!opened && items.isEmpty) {
      Navigator.pop(context, true);
      return;
    }
    setState(() {
      rows = items;
      visible = true;
      opened = true;
    });
  }

  @override
  void dispose() {
    reveal?.cancel();
    super.dispose();
  }

  String title(ReviewItem item) => item.provider == PersonalProvider.chatgpt
      ? 'ChatGPT · Account ${item.slot + 1}'
      : item.provider.label;
  void select(ReviewItem item) {
    setState(() {
      selected = item;
      controller = DeviceController(
        widget.accounts,
        widget.reader,
        item.provider,
        item.slot,
      );
    });
  }

  void back() {
    setState(() {
      selected = null;
      controller = null;
      rows = null;
    });
    scan();
  }

  @override
  Widget build(BuildContext context) {
    if (!visible) return const SizedBox.expand();
    final items = rows;
    final current = selected;
    final reason = widget.reason;
    void cancel() => Navigator.pop(context, false);
    final close = OutlinedButton(
      onPressed: cancel,
      child: Text(context.words.commonCancel),
    );
    final proceed = FilledButton(
      onPressed: () => Navigator.pop(context, true),
      child: Text(reason.action),
    );
    return PopScope<bool>(
      canPop: current == null,
      onPopInvokedWithResult: (didPop, result) {
        if (!didPop && selected != null) back();
      },
      child: Stack(
        children: [
          ModalBarrier(
            color: Colors.black54,
            onDismiss: cancel,
            semanticsLabel: MaterialLocalizations.of(
              context,
            ).modalBarrierDismissLabel,
          ),
          SafeArea(
            child: Dialog(
              constraints: const BoxConstraints(maxWidth: 460),
              insetPadding: const EdgeInsets.symmetric(
                horizontal: 16,
                vertical: 12,
              ),
              backgroundColor: Tones.of(context).raised,
              child: Padding(
                padding: const EdgeInsets.all(18),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Flexible(
                      child: SingleChildScrollView(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Semantics(
                              header: true,
                              child: text(
                                current == null ? reason.title : title(current),
                                20,
                                bold: true,
                              ),
                            ),
                            gap(14),
                            if (current != null)
                              DeviceControls(controller!, reviewOnly: true)
                            else if (items == null)
                              Semantics(
                                liveRegion: true,
                                child: text(
                                  context.words.optionsDepartureChecking,
                                  15,
                                  color: muted,
                                ),
                              )
                            else ...[
                              Semantics(
                                liveRegion: true,
                                child: text(
                                  items.isEmpty
                                      ? context.words.optionsDepartureNone
                                      : reason.detail,
                                  15,
                                  color: muted,
                                  height: 1.4,
                                ),
                              ),
                              gap(10),
                              for (final item in items)
                                ListTile(
                                  contentPadding: EdgeInsets.zero,
                                  title: Text(title(item)),
                                  subtitle: Text(item.label),
                                  trailing: const WpGlyph(Icons.chevron_right),
                                  onTap: () => select(item),
                                ),
                            ],
                          ],
                        ),
                      ),
                    ),
                    gap(12),
                    if (current != null)
                      OutlinedButton(
                        onPressed: back,
                        child: Text(context.words.optionsDepartureBack),
                      )
                    else if (items == null)
                      close
                    else if (MediaQuery.sizeOf(context).width >= 480)
                      Row(
                        children: [
                          Expanded(child: close),
                          gap(12),
                          Expanded(flex: 2, child: proceed),
                        ],
                      )
                    else ...[
                      proceed,
                      close,
                    ],
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
