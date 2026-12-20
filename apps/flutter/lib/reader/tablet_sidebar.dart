import 'package:flutter/material.dart';

import '../domain/personalization.dart';
import '../kit.dart';
import '../ui/navigation_mark.dart';
import 'destinations.dart';
import 'i18n/language.dart';

Future<void> showTabletSidebar(
  BuildContext context, {
  required Personalization prefs,
  required bool chats,
  required Destination selected,
  required bool searching,
  required ValueChanged<Destination> select,
  required VoidCallback search,
  required VoidCallback account,
}) async {
  final tabs = Destination.visible(prefs, phone: false, chats: chats);
  final direction = Directionality.of(context) == TextDirection.rtl
      ? 1.0
      : -1.0;
  final extra = [
    Destination.authors,
    Destination.series,
  ].where((d) => !tabs.contains(d));
  final next = await showGeneralDialog<VoidCallback>(
    context: context,
    useRootNavigator: false,
    barrierDismissible: true,
    barrierLabel: context.words.commonClose,
    barrierColor: Colors.black38,
    transitionDuration: motion(context, 310),
    transitionBuilder: (_, animation, _, panel) => SlideTransition(
      position: Tween(
        begin: Offset(direction, 0),
        end: Offset.zero,
      ).animate(animation.drive(CurveTween(curve: curve))),
      child: panel,
    ),
    pageBuilder: (c, _, _) {
      final w = c.words;
      final tones = Tones.of(c);
      Widget row(IconData icon, String label, bool active, VoidCallback open) {
        final accent = GlassSurface.selection(c);
        final foreground = tones == Tones.contrast
            ? Colors.black
            : Colors.white;
        return Semantics(
          selected: active,
          child: Press(
            label,
            () => Navigator.pop(c, open),
            Container(
              constraints: const BoxConstraints(minHeight: 50),
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              decoration: BoxDecoration(
                color: active
                    ? tones == Tones.contrast
                          ? accent
                          : const Color(0xff0071de)
                    : null,
                borderRadius: BorderRadius.circular(18),
              ),
              child: Row(
                spacing: 14,
                children: [
                  NavigationMark(icon, active ? foreground : accent, 22),
                  Expanded(
                    child: text(
                      label,
                      18,
                      color: active ? foreground : tones.ink,
                      weight: FontWeight.w500,
                    ),
                  ),
                ],
              ),
            ),
            radius: 18,
            grow: false,
          ),
        );
      }

      Widget destination(Destination tab) => row(
        tab.icon,
        tab.title(w),
        !searching && tab == selected,
        () => select(tab),
      );
      return Align(
        alignment: AlignmentDirectional.centerStart,
        child: GestureDetector(
          onHorizontalDragEnd: (event) {
            if ((event.primaryVelocity ?? 0) * direction > 120) {
              Navigator.maybePop(c);
            }
          },
          child: SizedBox(
            width: MediaQuery.textScalerOf(c).scale(18) > 24 ? 400 : 334,
            child: GlassSurface(
              radius: 26,
              child: Material(
                color: tones.raised.withValues(alpha: .69),
                child: SafeArea(
                  minimum: const EdgeInsets.symmetric(
                    horizontal: 15,
                    vertical: 12,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: circle(
                          w.commonClose,
                          Icons.view_sidebar_outlined,
                          () => Navigator.pop(c),
                          flat: true,
                        ),
                      ),
                      Expanded(
                        child: ListView(
                          primary: false,
                          padding: const EdgeInsets.symmetric(vertical: 10),
                          children: [
                            row(
                              Icons.search,
                              w.appTabSearch,
                              searching,
                              search,
                            ),
                            for (final tab in tabs) destination(tab),
                            if (extra.isNotEmpty) ...[
                              Padding(
                                padding: const EdgeInsetsDirectional.fromSTEB(
                                  16,
                                  32,
                                  0,
                                  8,
                                ),
                                child: text(
                                  w.appTabLibrary,
                                  16,
                                  bold: true,
                                  color: tones.secondary,
                                ),
                              ),
                              for (final tab in extra) destination(tab),
                            ],
                          ],
                        ),
                      ),
                      row(
                        Icons.person_outline,
                        w.settingsAccount,
                        false,
                        account,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
  if (context.mounted) next?.call();
}
