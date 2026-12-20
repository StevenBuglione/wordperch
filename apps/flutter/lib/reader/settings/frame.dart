import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'menu.dart';
import 'route.dart';

Future<void> openSettingsMenu(
  BuildContext context,
  Widget page,
  ReaderLocation location,
) {
  if (!displayOf(context).mobile) {
    return showPage<void>(context, page, location: location);
  }
  return showModalBottomSheet<void>(
    context: context,
    routeSettings: RouteSettings(arguments: location),
    isScrollControlled: true,
    useSafeArea: true,
    elevation: 0,
    backgroundColor: Colors.transparent,
    showDragHandle: false,
    constraints: const BoxConstraints(),
    sheetAnimationStyle: AnimationStyle(
      duration: motion(context, 385),
      reverseDuration: motion(context, 290),
    ),
    builder: (context) => settingsBounds(page),
  );
}

class SettingsFrame extends StatefulWidget {
  const SettingsFrame(
    this.sections,
    this.header,
    this.name, {
    required this.tvFooter,
    this.initial,
    super.key,
  });
  final List<SettingsSection> sections;
  final Widget header;
  final String name, tvFooter;
  final String? initial;

  @override
  State<SettingsFrame> createState() => _SettingsFrameState();
}

class _SettingsFrameState extends State<SettingsFrame> {
  late String chosen = widget.initial ?? 'reading';
  final rail = FocusScopeNode(debugLabel: 'Settings categories');
  final body = FocusScopeNode(debugLabel: 'Settings options');

  @override
  void dispose() {
    rail.dispose();
    body.dispose();
    super.dispose();
  }

  void enter() {
    if (!mounted) return;
    final first = ReadingOrderTraversalPolicy().findFirstFocus(body);
    first?.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final compact = d.mobile;
    final sections = widget.sections;
    final current =
        sections.where((e) => e.id == chosen).firstOrNull ?? sections.first;
    void select(SettingsSection item, {bool preview = false}) {
      if (item.external || compact) {
        if (!preview) {
          final inSheet =
              compact && ModalRoute.of(context) is ModalBottomSheetRoute;
          unawaited(
            compact
                ? Navigator.of(context).push(
                    SettingsDetail<void>(
                      sheet: inSheet && !item.external,
                      builder: (_) => item.page,
                      settings: RouteSettings(arguments: item.location),
                      reduced: MediaQuery.disableAnimationsOf(context),
                    ),
                  )
                : showPage<void>(context, item.page, location: item.location),
          );
        }
        return;
      }
      if (chosen != item.id) setState(() => chosen = item.id);
      if (tv && !preview) {
        WidgetsBinding.instance.addPostFrameCallback((_) => enter());
      }
    }

    final menu = SettingsMenu(
      sections,
      widget.name,
      selected: compact ? null : current.id,
      select: select,
    );
    if (compact && widget.initial == current.id) return current.page;
    if (compact) return menu;
    final margin = tv
        ? d.w * .047
        : d.w < 900
        ? 20.0
        : 40.0;
    return Scaffold(
      body: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (tv)
              Padding(
                padding: EdgeInsets.fromLTRB(margin, d.h * .055, margin, 28),
                child: Semantics(
                  header: true,
                  child: text(
                    context.words.settingsTitle,
                    52,
                    bold: true,
                    lines: 1,
                  ),
                ),
              )
            else
              SizedBox(height: 80, child: widget.header),
            Expanded(
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  margin,
                  0,
                  margin,
                  tv ? d.h * .06 : 20,
                ),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    SizedBox(
                      width: tv
                          ? d.w * .29
                          : d.w < 900
                          ? d.w * .285
                          : 250,
                      child: FocusScope(
                        node: rail,
                        onKeyEvent: (_, e) {
                          if (tv &&
                              e is KeyDownEvent &&
                              e.logicalKey == LogicalKeyboardKey.arrowRight) {
                            enter();
                            return KeyEventResult.handled;
                          }
                          return KeyEventResult.ignored;
                        },
                        child: tv
                            ? Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Expanded(child: menu),
                                  gap(12),
                                  text(
                                    widget.tvFooter,
                                    24,
                                    color: muted,
                                    lines: 2,
                                  ),
                                ],
                              )
                            : d.portraitTablet
                            ? GlassSurface(
                                radius: 26,
                                child: Padding(
                                  padding: const EdgeInsets.fromLTRB(
                                    9,
                                    10,
                                    9,
                                    0,
                                  ),
                                  child: menu,
                                ),
                              )
                            : menu,
                      ),
                    ),
                    SizedBox(
                      width: tv
                          ? d.w * .05
                          : d.w < 900
                          ? 16
                          : 28,
                    ),
                    Expanded(
                      child: Align(
                        alignment: Alignment.topLeft,
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: tv ? double.infinity : 720,
                          ),
                          child: FocusScope(
                            node: body,
                            onKeyEvent: (_, e) {
                              if (tv &&
                                  e is KeyDownEvent &&
                                  e.logicalKey ==
                                      LogicalKeyboardKey.arrowLeft) {
                                rail.requestFocus();
                                return KeyEventResult.handled;
                              }
                              return KeyEventResult.ignored;
                            },
                            child: DetailHeading(
                              current.title,
                              key: ValueKey(current.id),
                              child: current.page,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
