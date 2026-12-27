import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/marketplace.dart' show PluginRefusal;
import '../data/offline/storage.dart';
import '../domain/ai_problems.dart';
import '../domain/chosen_files.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/couch/button.dart';
import '../ui/couch/notice.dart';
import '../ui/glass_notice.dart';
import '../ui/reader_sheet.dart';
import 'i18n/language.dart';
import 'navigation.dart';
import 'settings/heading.dart';
import 'swiped_page.dart';
import 'tab_places.dart';

export '../ui/adaptive.dart';
export 'navigation.dart';

String humanError(Object e) {
  if (e is StorageFailure) {
    return 'Couldn’t save this change. Check device storage and try again.';
  }
  if (e is FilesRefused) return e.reason;
  if (e is PluginRefusal) return e.detail;
  if (e is ApiFailure) {
    if (e.code == 'not_in_this_app') {
      return 'Do this on your server’s web page.';
    }
    if (aiProblem(e.code) case final String problem) return problem;
    if (e.code == 'reading_app_limit') {
      return 'You have 20 reading apps. Revoke one you no longer use first.';
    }
    if (e.code == 'agent_token_limit') {
      return 'You have 10 agent tokens. Revoke one you no longer use first.';
    }
    if (e.code == 'api_key_limit') {
      return 'You have 20 live keys. Revoke one you no longer use first.';
    }
    if (_accountProblem(e.code) case final String problem) return problem;
    if (e.code == 'no_library') {
      return 'This account has no library yet. Add books or connect a library first.';
    }
    if (e.code == 'borrower_has_book') return 'They can already open it.';
    if (e.code == 'loan_age_limit') return 'It’s outside their age limit.';
    if (e.code == 'lending_off') {
      return 'Your server’s owner has turned lending off.';
    }
    if (e.code == 'installation_key_required') {
      return 'Your server can’t open its key. Its messages say what to fix.';
    }
    if (e.code == 'audio_unplayable') {
      return 'This file won’t play here. Try another chapter.';
    }
    if (e.code == 'audiobook_changed') {
      return 'This audiobook was just updated. Try again in a few minutes.';
    }
    if (e.code == 'file_exists') {
      return 'A book with this file name is already there.';
    }
    if (e.code == 'unexpected_file_type') {
      return 'That file won’t work here. Choose a different one.';
    }
    if (e.status == 413) return 'That file is too large.';
    if (e.libraryRejected) {
      return 'The library declined this key. Check the account or enter a new key.';
    }
    if (e.code == 'upstream_version') {
      return 'This library version isn’t supported.';
    }
    if (e.code == 'library_plugin_off') {
      return 'The plugin this library needs is turned off or isn’t installed. The person who runs your server can turn it on under Plugins.';
    }
    if (e.code == 'upstream_unavailable') {
      return 'The library is offline. Try again in a moment.';
    }
    if (e.code == 'admin_account_protected') {
      return 'This is the admin’s own account. Change its password in Settings.';
    }
    if (e.signedOut) return 'Sign in again to continue.';
    if (e.status == 403) return 'This account doesn’t have access.';
    if (e.status == 429) return 'Please wait a moment before trying again.';
    if (e.status == 409 || e.status == 412) {
      return 'This changed on another device. Review the latest version.';
    }
    if (e.unavailable) {
      return 'Can’t reach your server. Check the connection and try again.';
    }
    if (e.status == 404) return 'This item is no longer in your library.';
  }
  return 'That didn’t work. Please try again.';
}

String? _accountProblem(String code) => switch (code) {
  'app_update_required' => 'Update the app to keep using this server.',
  'library_account_in_use' =>
    'Another reader here already uses that Kavita account.',
  'last_sign_in_method' => 'Keep at least one way to sign in.',
  'admin_account_protected' =>
    'This is the admin’s own account. Get a code on the server computer first.',
  _ => null,
};

Future<T> orKept<T>(Future<T> asked, Future<T>? shown) => asked.onError(
  (error, _) => shown!,
  test: (error) => shown != null && error is ApiFailure && error.unavailable,
);

class Pending<T> extends StatelessWidget {
  const Pending(
    this.future,
    this.content, {
    super.key,
    this.retry,
    this.alternative,
    this.initial,
    this.waiting,
    this.failure,
  });
  final T? initial;
  final Widget? waiting;
  final Widget Function(Object)? failure;
  final Future<T> future;
  final Widget Function(T) content;
  final VoidCallback? retry, alternative;
  @override
  Widget build(BuildContext context) => FutureBuilder<T>(
    future: future,
    initialData: initial,
    builder: (c, s) {
      if (!s.hasData && s.connectionState != ConnectionState.done) {
        return waiting ??
            const Center(child: CircularProgressIndicator.adaptive());
      }
      if (s.hasError) {
        return failure?.call(s.error!) ??
            Notice(
              humanError(s.error!),
              retry: retry,
              alternative: alternative,
            );
      }
      return content(s.data as T);
    },
  );
}

class Notice extends StatelessWidget {
  const Notice(this.message, {super.key, this.retry, this.alternative});
  final String message;
  final VoidCallback? retry, alternative;
  @override
  Widget build(BuildContext context) => televisionOf(context)
      ? _CouchNotice(this)
      : Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(26),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Semantics(
                  liveRegion: true,
                  child: text(
                    message,
                    18,
                    color: muted,
                    align: TextAlign.center,
                    phone: PhoneText.body,
                  ),
                ),
                if (retry != null) ...[
                  gap(20),
                  action(context.words.commonTryAgain, Icons.refresh, retry!),
                ],
                if (alternative != null) ...[
                  gap(12),
                  action(
                    context.words.appChangeServer,
                    Icons.dns_outlined,
                    alternative!,
                  ),
                ],
              ],
            ),
          ),
        );
}

class _CouchNotice extends StatelessWidget {
  const _CouchNotice(this.notice);
  final Notice notice;

  @override
  Widget build(BuildContext context) => Center(
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 900),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(
            notice.message,
            29,
            color: Tones.of(context).secondary,
            align: TextAlign.center,
          ),
          gap(34),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 20,
            runSpacing: 16,
            children: [
              if (notice.retry case final retry?)
                CouchButton(
                  context.words.commonTryAgain,
                  Icons.refresh,
                  retry,
                  first: true,
                ),
              if (notice.alternative case final other?)
                CouchButton(context.words.appChangeServer, null, other),
            ],
          ),
        ],
      ),
    ),
  );
}

EdgeInsets flowInsets(BuildContext context, EdgeInsets inside) =>
    inside +
    HeadingRoom.inset(context) +
    EdgeInsets.only(bottom: MediaQuery.paddingOf(context).bottom);

Future<T?> showPage<T>(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
  bool allowSnapshotting = true,
  bool overAll = false,
}) {
  final staying = StayingPage(page);
  final settings = RouteSettings(arguments: location);
  return Navigator.of(context, rootNavigator: overAll).push<T>(
    SwipedRoute.fits(context)
        ? SwipedRoute(
            still: MediaQuery.disableAnimationsOf(context),
            allowSnapshotting: allowSnapshotting,
            settings: settings,
            builder: (_) => staying,
          )
        : MaterialPageRoute(
            allowSnapshotting: allowSnapshotting,
            settings: settings,
            builder: (_) => staying,
          ),
  );
}

Future<T?> showPanel<T>(BuildContext context, Widget child) {
  final d = displayOf(context);
  final phone = d.mobile;
  return showReaderSheet<T>(
    context: context,
    rounded: true,
    backgroundColor: Tones.of(context).raised,
    constraints: BoxConstraints(
      maxWidth: d.couch ? UiSize.tvSheet : UiSize.sheet,
    ),
    builder: (c) => Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(c).bottom),
      child: SafeArea(
        top: false,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Padding(
              padding: EdgeInsets.only(bottom: 12),
              child: SheetGrip(),
            ),
            Flexible(
              child: SingleChildScrollView(
                padding: EdgeInsets.fromLTRB(
                  onPhone(context, UiEdge.page, 22),
                  0,
                  onPhone(context, UiEdge.page, 22),
                  24,
                ),
                child: SizedBox(
                  width: phone ? double.infinity : null,
                  child: child,
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

void toast(BuildContext context, String label, {NoticeAction? action}) {
  final d = displayOf(context);
  if (d.mobile) {
    showGlassNotice(context, label, action: action);
    return;
  }
  if (d.couch && action == null) return showCouchNotice(context, label);
  ScaffoldMessenger.of(context)
    ..clearSnackBars()
    ..showSnackBar(
      SnackBar(
        content: Text(label),
        duration: action == null
            ? const Duration(seconds: 4)
            : const Duration(seconds: 20),
        action: action == null
            ? null
            : SnackBarAction(label: action.label, onPressed: action.tap),
      ),
    );
}

void toastUnseen(BuildContext context, String label) =>
    displayOf(context).mobile
    ? announce(context, label)
    : toast(context, label);

void announce(BuildContext context, String label) {
  unawaited(
    SemanticsService.sendAnnouncement(
      View.of(context),
      label,
      Directionality.of(context),
    ),
  );
}

class DetailHeading extends InheritedWidget {
  const DetailHeading(this.title, {required super.child, super.key});
  final String title;
  @override
  bool updateShouldNotify(DetailHeading oldWidget) => title != oldWidget.title;
}

class Subpage extends StatelessWidget {
  const Subpage(this.title, this.child, {super.key, this.actions = const []})
    : flows = false;

  Subpage.flowing(
    this.title,
    WidgetBuilder content, {
    super.key,
    this.actions = const [],
  }) : flows = true,
       child = Builder(builder: content);

  final bool flows;
  final String title;
  final Widget child;
  final List<Widget> actions;
  @override
  Widget build(BuildContext context) {
    final heading = context.dependOnInheritedWidgetOfExactType<DetailHeading>();
    if (heading != null) {
      final tv = displayOf(context).couch;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    heading.title,
                    tv ? 40 : 30,
                    bold: true,
                    lines: 2,
                    phone: PhoneText.title,
                  ),
                ),
              ),
              if (actions.isNotEmpty)
                Flexible(
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: actions,
                    ),
                  ),
                ),
            ],
          ),
          gap(tv ? 24 : 12),
          Expanded(child: child),
        ],
      );
    }
    if (displayOf(context).mobile) {
      return PreferencePage(
        title,
        flows ? child : SafeArea(top: false, child: child),
        actions: actions,
        underHeader: flows,
      );
    }
    return Scaffold(
      appBar: AppBar(
        backgroundColor: Tones.of(context).canvas,
        scrolledUnderElevation: 0,
        leading: Navigator.canPop(context)
            ? Center(
                child: circle(
                  context.words.commonBack,
                  Icons.arrow_back_ios_new,
                  () => Navigator.maybePop(context),
                  flat: true,
                ),
              )
            : null,
        title: Text(title),
        actions: actions,
      ),
      body: SafeArea(child: child),
    );
  }
}
