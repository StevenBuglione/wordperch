import 'package:flutter/cupertino.dart'
    show CupertinoAlertDialog, CupertinoDialogAction, showCupertinoDialog;
import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';

EdgeInsets accountInsets(BuildContext context, {double other = 20}) =>
    displayOf(context).mobile
    ? EdgeInsets.fromLTRB(
        16,
        displayOf(context).short ? 6 : 14,
        16,
        16 + MediaQuery.paddingOf(context).bottom,
      )
    : EdgeInsets.all(other);

class AccountPanel<T> extends StatefulWidget {
  const AccountPanel(this.title, this.fetch, this.content, {super.key});
  final String title;
  final Future<T> Function() fetch;
  final Widget Function(
    BuildContext,
    T,
    Future<void> Function(Future<T> Function()),
  )
  content;
  @override
  State<AccountPanel<T>> createState() => _AccountPanel<T>();
}

class _AccountPanel<T> extends State<AccountPanel<T>> {
  late Future<T> request = widget.fetch();
  T? snapshot;
  bool saving = false;
  Future<void> update(Future<T> Function() operation) async {
    if (saving || !mounted) return;
    setState(() => saving = true);
    try {
      final value = await operation();
      if (mounted) {
        setState(() {
          snapshot = value;
        });
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  void reload() {
    if (!saving) {
      setState(() {
        snapshot = null;
        request = widget.fetch();
      });
    }
  }

  @override
  Widget build(BuildContext context) => PreferencePage(
    widget.title,
    Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: displayOf(context).couch ? 960 : 760,
        ),
        child: Column(
          children: [
            SizedBox(
              height: 4,
              child: saving && ModalRoute.isCurrentOf(context) != false
                  ? const LinearProgressIndicator()
                  : null,
            ),
            Expanded(
              child: Pending(
                request,
                (v) => AbsorbPointer(
                  absorbing: saving,
                  child: widget.content(context, snapshot ?? v, update),
                ),
                retry: reload,
              ),
            ),
          ],
        ),
      ),
    ),
    actions: [
      if (displayOf(context).mobile)
        AbsorbPointer(
          absorbing: saving,
          child: circle(context.words.adminRefresh, Icons.refresh, reload),
        )
      else
        IconButton(
          tooltip: context.words.adminRefresh,
          onPressed: saving ? null : reload,
          icon: const WpGlyph(Icons.refresh),
        ),
    ],
  );
}

class AccountGroup extends StatelessWidget {
  const AccountGroup(this.title, this.rows, {super.key});
  final String title;
  final List<Widget> rows;
  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? PhoneGroup(rows, title: title)
      : Padding(
          padding: const EdgeInsets.only(bottom: 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 0, 12, 10),
                child: text(
                  title,
                  displayOf(context).couch ? 22 : 16,
                  bold: true,
                  color: muted,
                ),
              ),
              Ink(
                decoration: pane(radius: 20),
                child: Column(children: rows),
              ),
            ],
          ),
        );
}

Future<bool> confirmChange(
  BuildContext context,
  String title,
  String detail,
  String accept,
) async {
  if (displayOf(context).mobile) {
    return await showCupertinoDialog<bool>(
          context: context,
          builder: (c) => CupertinoAlertDialog(
            title: Text(title),
            content: Text(detail),
            actions: [
              CupertinoDialogAction(
                isDefaultAction: true,
                onPressed: () => Navigator.of(c).pop(false),
                child: Text(context.words.commonCancel),
              ),
              CupertinoDialogAction(
                isDestructiveAction: true,
                onPressed: () => Navigator.of(c).pop(true),
                child: Text(accept),
              ),
            ],
          ),
        ) ??
        false;
  }
  return await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(title),
          content: Text(detail),
          actions: [
            TextButton(
              autofocus: true,
              onPressed: () => Navigator.pop(c, false),
              child: Text(context.words.commonCancel),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(accept),
            ),
          ],
        ),
      ) ??
      false;
}
