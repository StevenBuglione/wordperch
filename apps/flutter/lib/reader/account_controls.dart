import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoActivityIndicator,
        CupertinoSliverRefreshControl,
        CupertinoAlertDialog,
        showCupertinoDialog;
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/dialog_choice.dart';
import '../ui/spoken_barrier.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/pane.dart';
import 'settings/phone_rows.dart';
import 'wide/column.dart';

EdgeInsets accountInsets(BuildContext context, {double other = 20}) =>
    displayOf(context).mobile
    ? EdgeInsets.fromLTRB(
        16,
        displayOf(context).short ? 6 : 14,
        16,
        16 + MediaQuery.paddingOf(context).bottom,
      )
    : EdgeInsets.all(other);

EdgeInsets formInsets(BuildContext context) =>
    accountInsets(context) +
    HeadingRoom.inset(context) +
    EdgeInsets.symmetric(
      horizontal: displayOf(context).roomy && SettingsPane.of(context) == null
          ? WideColumn.side(context, most: WideColumn.words) - 16
          : 0,
    );

typedef AccountUpdate<T> = Future<void> Function(Future<T> Function());

class AccountList extends ListView {
  AccountList(
    this.refresh, {
    required super.children,
    super.keyboardDismissBehavior,
    super.padding,
    super.key,
  }) : super(physics: _physics(refresh));

  AccountList.builder(
    this.refresh, {
    required super.itemBuilder,
    required int super.itemCount,
    super.padding,
    super.key,
  }) : super.builder(physics: _physics(refresh));

  final RefreshCallback? refresh;
  static ScrollPhysics? _physics(RefreshCallback? refresh) => refresh == null
      ? null
      : const BouncingScrollPhysics(parent: AlwaysScrollableScrollPhysics());

  @override
  List<Widget> buildSlivers(BuildContext context) => [
    if (refresh != null) ...[
      const SliverToBoxAdapter(child: HeadingRoom()),
      CupertinoSliverRefreshControl(onRefresh: refresh),
    ],
    ...super.buildSlivers(context),
  ];
}

class AccountPanel<T> extends StatefulWidget {
  AccountPanel(
    this.title,
    this.fetch,
    Widget Function(BuildContext, T, AccountUpdate<T>) build, {
    super.key,
  }) : content = ((c, value, update, _) => build(c, value, update)),
       pullToRefresh = false;

  const AccountPanel.list(this.title, this.fetch, this.content, {super.key})
    : pullToRefresh = true;
  final String title;
  final Future<T> Function() fetch;
  final Widget Function(BuildContext, T, AccountUpdate<T>, RefreshCallback?)
  content;
  final bool pullToRefresh;
  @override
  State<AccountPanel<T>> createState() => _AccountPanel<T>();
}

class _AccountPanel<T> extends State<AccountPanel<T>> {
  late Future<T> request = widget.fetch();
  T? snapshot;
  bool saving = false, refreshing = false;
  bool get phone => displayOf(context).mobile;
  bool get pull => widget.pullToRefresh && phone;
  late final AppLifecycleListener life;

  @override
  void initState() {
    super.initState();
    life = AppLifecycleListener(onResume: () => unawaited(renew()));
  }

  @override
  void dispose() {
    life.dispose();
    super.dispose();
  }

  Future<void> renew() async {
    if (saving || !phone) return;
    try {
      final value = await widget.fetch();
      if (mounted && !saving) setState(() => snapshot = value);
    } on Object catch (_) {}
  }

  Future<void> refresh() => update(widget.fetch, pulling: true);
  Future<void> update(
    Future<T> Function() operation, {
    bool pulling = false,
  }) async {
    if (saving || !mounted) return;
    setState(() {
      saving = true;
      refreshing = pulling;
    });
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
      if (mounted) {
        setState(() {
          saving = false;
          refreshing = false;
        });
      }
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
          maxWidth: displayOf(context).couch
              ? 960
              : SettingsPane.holds(context)
              ? double.infinity
              : settingsColumn(context, 760),
        ),
        child: Column(
          children: [
            if (!phone)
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
                  child: Builder(
                    builder: (context) => widget.content(
                      context,
                      snapshot ?? v,
                      update,
                      pull ? refresh : null,
                    ),
                  ),
                ),
                waiting: pull
                    ? const Center(child: CupertinoActivityIndicator())
                    : null,
                retry: reload,
              ),
            ),
          ],
        ),
      ),
    ),
    underHeader: phone,
    actions: [
      if (phone) ...[
        if (saving && !refreshing)
          const SizedBox.square(
            dimension: 44,
            child: Center(child: CupertinoActivityIndicator()),
          )
        else if (MediaQuery.accessibleNavigationOf(context))
          AbsorbPointer(
            absorbing: saving,
            child: circle(context.words.adminRefresh, Icons.refresh, reload),
          ),
      ] else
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
                  22,
                  bold: true,
                  color: muted,
                  phone: PhoneText.second,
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
  Worded title,
  Worded detail,
  Worded accept,
) async {
  if (displayOf(context).mobile) {
    return await showCupertinoDialog<bool>(
          context: context,
          builder: (c) => CupertinoAlertDialog(
            title: dialogWords(title(c.words)),
            content: dialogWords(detail(c.words)),
            actions: [
              DialogChoice(
                isDefaultAction: true,
                onPressed: () => Navigator.of(c).pop(false),
                child: dialogWords(c.words.commonCancel),
              ),
              DialogChoice(
                isDestructiveAction: true,
                onPressed: () => Navigator.of(c).pop(true),
                child: dialogWords(accept(c.words)),
              ),
            ],
          ),
        ) ??
        false;
  }
  return await showSpokenDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(title(c.words)),
          content: Text(detail(c.words)),
          actions: [
            TextButton(
              autofocus: true,
              onPressed: () => Navigator.pop(c, false),
              child: Text(c.words.commonCancel),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(accept(c.words)),
            ),
          ],
        ),
      ) ??
      false;
}
