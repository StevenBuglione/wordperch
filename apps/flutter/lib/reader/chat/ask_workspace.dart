import 'package:material_ui/material_ui.dart';

import '../../data/conversations.dart';
import '../../kit.dart';
import '../ask.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import 'chats.dart';
import 'phone_history.dart';

class AskWorkspace extends StatelessWidget {
  const AskWorkspace(
    this.session, {
    super.key,
    required this.active,
    required this.history,
    required this.toggleHistory,
    required this.onThread,
    required this.open,
    this.activityButton,
  });
  final LibrarySession session;
  final bool active, history;
  final ValueChanged<bool> toggleHistory;
  final ValueChanged<String> onThread;
  final Future<void> Function(String?) open;
  final Widget? activityButton;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final inline = d.wide && !d.couch;
    final words = context.words;
    final width = inline
        ? (d.w * .28).clamp(308.0, 380.0)
        : d.couch
        ? 690.0
        : d.mobile
        ? (d.w - 44).clamp(248.0, 450.0)
        : d.w.clamp(0.0, 480.0);
    final duration = motion(context, 265);
    final modal = history && !inline;
    void toggle(bool value) {
      FocusManager.instance.primaryFocus?.unfocus();
      toggleHistory(value);
    }

    final drawer = FocusScope(
      autofocus: !inline,
      child: Material(
        color: Tones.of(context).raised,
        borderRadius: const BorderRadius.horizontal(right: Radius.circular(24)),
        clipBehavior: Clip.antiAlias,
        child: SizedBox(
          width: width,
          child: Padding(
            padding: d.mobile
                ? MediaQuery.paddingOf(Navigator.of(context).context)
                : EdgeInsets.zero,
            child: Chats(
              Conversations(session.api, session.reader.id),
              feed: session.activity,
              active: active,
              close: () => toggle(false),
              open: open,
            ),
          ),
        ),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedPadding(
          duration: duration,
          curve: curve,
          padding: EdgeInsets.only(left: history && inline ? width : 0),
          child: ExcludeFocus(
            excluding: modal,
            child: ExcludeSemantics(
              excluding: modal,
              child: AskPage(
                session,
                onThread: onThread,
                paneHeader: (title) => Row(
                  children: [
                    Expanded(
                      child: Semantics(
                        header: true,
                        child: d.mobile && title == words.appTabChats
                            ? PhoneTitle(title, landscape: d.short)
                            : text(
                                title,
                                title == words.appTabChats
                                    ? d.couch
                                          ? 44
                                          : 34
                                    : d.couch
                                    ? 28
                                    : 18,
                                tracking: -1,
                                lines: 1,
                                bold: true,
                              ),
                      ),
                    ),
                    ?activityButton,
                    GlassSurface(
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (!inline || !history)
                            circle(
                              words.composerHistory,
                              d.mobile
                                  ? Icons.access_time
                                  : Icons.history_rounded,
                              () => toggle(true),
                              flat: true,
                              size: d.couch
                                  ? 64
                                  : d.mobile
                                  ? 48
                                  : 44,
                            ),
                          circle(
                            words.aiNewChat,
                            Icons.edit_square,
                            () => open(null),
                            flat: true,
                            size: d.couch
                                ? 64
                                : d.mobile
                                ? 48
                                : 44,
                          ),
                        ],
                      ),
                    ),
                    if (PhoneChrome.accountOf(context) case final profile?) ...[
                      gap(10),
                      profile,
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
        if (d.touchTools && active)
          PhoneHistory(
            open: history,
            close: () => toggle(false),
            width: width,
            child: drawer,
          )
        else if (modal)
          ModalBarrier(
            color: Colors.black45,
            onDismiss: () => toggle(false),
            semanticsLabel: words.commonClose,
          ),
        if (history && !d.touchTools)
          Align(
            alignment: Alignment.centerLeft,
            child: TweenAnimationBuilder<double>(
              duration: duration,
              curve: curve,
              tween: Tween(begin: -1, end: 0),
              builder: (c, x, child) => FractionalTranslation(
                translation: Offset(x, 0),
                child: child,
              ),
              child: drawer,
            ),
          ),
      ],
    );
  }
}
