import 'package:flutter/foundation.dart';
import 'screen_kind.dart' if (dart.library.js_interop) 'screen_kind_web.dart';
import 'i18n/language.dart';
import '../data/offline/storage.dart';
import 'navigation.dart';
export 'navigation.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../kit.dart';
import '../presets.dart';

class DisplayScope extends InheritedWidget {
  const DisplayScope(this.tv, {required super.child, super.key});
  final bool tv;
  @override
  bool updateShouldNotify(DisplayScope old) => old.tv != tv;
}

Display displayOf(BuildContext context) {
  final size = MediaQuery.sizeOf(context);
  final tv =
      context.dependOnInheritedWidgetOfExactType<DisplayScope>()?.tv ?? false;
  if (kIsWeb && !tv) return browserDisplay(size, phoneScreen: browserPhone);
  return Display.fromSize(size.width, size.height, tv: tv);
}

// Only the production reader uses the WebPlatform device boundaries. The
// Playground has independent fixed review presets.
Display browserDisplay(Size size, {required bool phoneScreen}) {
  final width = size.width;
  final phone = width < 600 || (phoneScreen && width < 1100);
  final short = phone && size.height < 540 && width >= 520;
  final name = short
      ? 'landscape'
      : phone
      ? 'phone'
      : width < 800
      ? 'compact'
      : width < 1100
      ? 'pad'
      : 'web';
  return Display(name, 'Window', width, size.height);
}

String humanError(Object e) {
  if (e is StorageFailure) {
    return 'Couldn’t save this change. Check device storage and try again.';
  }
  if (e is ApiFailure) {
    if (e.code == 'reading_app_limit') {
      return 'You have 20 reading apps. Revoke one you no longer use first.';
    }
    if (e.code == 'agent_token_limit') {
      return 'You have 10 agent tokens. Revoke one you no longer use first.';
    }
    if (e.code == 'api_key_limit') {
      return 'You have 20 live keys. Revoke one you no longer use first.';
    }
    if (e.code == 'borrower_has_book') return 'They can already open it.';
    if (e.code == 'loan_age_limit') return 'It’s outside their age limit.';
    if (e.code == 'lending_off') {
      return 'Your server’s owner has turned lending off.';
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

class Pending<T> extends StatelessWidget {
  const Pending(
    this.future,
    this.content, {
    super.key,
    this.retry,
    this.alternative,
  });
  final Future<T> future;
  final Widget Function(T) content;
  final VoidCallback? retry, alternative;
  @override
  Widget build(BuildContext context) => FutureBuilder<T>(
    future: future,
    builder: (c, s) {
      if (s.connectionState != ConnectionState.done) {
        return const Center(child: CircularProgressIndicator.adaptive());
      }
      if (s.hasError) {
        return Notice(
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
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      padding: const EdgeInsets.all(26),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(message, 18, color: muted, align: TextAlign.center),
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

Future<T?> showPage<T>(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
}) => Navigator.of(context).push<T>(
  MaterialPageRoute(
    settings: RouteSettings(arguments: location),
    builder: (_) => page,
  ),
);
Future<T?> showPanel<T>(BuildContext context, Widget child) =>
    showModalBottomSheet<T>(
      context: context,
      showDragHandle: true,
      barrierColor: AccessScope.opaque(context)
          ? Tones.of(context).canvas.withValues(alpha: .94)
          : null,
      useSafeArea: true,
      isScrollControlled: true,
      backgroundColor: Tones.of(context).raised,
      constraints: BoxConstraints(
        maxWidth: displayOf(context).couch ? 880 : 604,
      ),
      builder: (c) => Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(c).bottom),
        child: SafeArea(
          top: false,
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(22, 0, 22, 24),
            child: child,
          ),
        ),
      ),
    );
void toast(BuildContext context, String label) {
  ScaffoldMessenger.of(context)
    ..clearSnackBars()
    ..showSnackBar(SnackBar(content: Text(label)));
}

/// Reuse full pages in the Settings detail column. Routes pushed by the
/// embedded panel are siblings of this scope and retain their own app bars.
class DetailHeading extends InheritedWidget {
  const DetailHeading(this.title, {required super.child, super.key});
  final String title;
  @override
  bool updateShouldNotify(DetailHeading oldWidget) => title != oldWidget.title;
}

class Subpage extends StatelessWidget {
  const Subpage(this.title, this.child, {super.key, this.actions = const []});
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
