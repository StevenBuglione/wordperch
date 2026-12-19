import 'package:flutter/material.dart';

import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'destinations.dart';
import 'i18n/language.dart';
import 'library_session.dart';

class WorkspaceFrame extends StatelessWidget {
  const WorkspaceFrame({
    super.key,
    required this.session,
    required this.selected,
    required this.scrolled,
    required this.expandedNote,
    required this.nav,
    required this.body,
    required this.account,
    required this.activity,
    required this.search,
    required this.back,
  });
  final LibrarySession session;
  final Destination selected;
  final bool scrolled, expandedNote;
  final Widget nav, body, account, activity;
  final VoidCallback search, back;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final controls = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: d.couch ? 16 : 8,
      children: [
        activity,
        if (d.mobile) circle(context.words.appTabSearch, Icons.search, search),
        account,
      ],
    );
    final phone = Stack(
      fit: StackFit.expand,
      children: [
        body,
        if (selected == Destination.home && !scrolled) ...[
          if (!d.short)
            Positioned(top: 8, right: 16, child: controls)
          else
            Positioned(
              top: 8,
              right: 8,
              child: Column(
                spacing: 8,
                children: [
                  account,
                  activity,
                  circle(context.words.appTabSearch, Icons.search, search),
                ],
              ),
            ),
        ],
      ],
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        if (selected == Destination.home ||
            selected == Destination.ask ||
            selected == Destination.notebook ||
            selected == Destination.library)
          Positioned.fill(
            child: IgnorePointer(
              child: ListenableBuilder(
                listenable: session,
                builder: (_, _) => FutureBuilder(
                  future: session.home,
                  builder: (_, snapshot) => BookLight(
                    session,
                    snapshot.data?.featured,
                    const SizedBox.expand(),
                    dim: selected == Destination.home
                        ? .32
                        : selected == Destination.ask
                        ? .55
                        : .78,
                  ),
                ),
              ),
            ),
          ),
        PopScope(
          canPop: selected == Destination.home,
          onPopInvokedWithResult: (popped, _) {
            if (!popped) back();
          },
          child: d.short
              ? Row(
                  children: [
                    if (!expandedNote) ...[gap(6), nav],
                    Expanded(child: phone),
                  ],
                )
              : Column(
                  children: [
                    if (!d.mobile && !expandedNote)
                      SizedBox(
                        height: d.couch ? 102 : 78,
                        child: LayoutBuilder(
                          builder: (context, box) {
                            final wide = d.w >= 960;
                            final room = d.couch
                                ? 320.0
                                : wide
                                ? 108.0
                                : (d.w < 720 ? 64.0 : 108.0);
                            return Padding(
                              padding: EdgeInsets.symmetric(
                                horizontal: d.couch
                                    ? 64
                                    : wide
                                    ? 36
                                    : 16,
                              ),
                              child: Row(
                                children: [
                                  if (wide) gap(room),
                                  Expanded(
                                    child: Align(
                                      alignment: wide
                                          ? Alignment.center
                                          : Alignment.centerLeft,
                                      child: nav,
                                    ),
                                  ),
                                  SizedBox(
                                    width: room,
                                    child: Align(
                                      alignment: Alignment.centerRight,
                                      child: FittedBox(
                                        fit: BoxFit.scaleDown,
                                        child: controls,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            );
                          },
                        ),
                      ),
                    Expanded(child: d.mobile ? phone : body),
                    if (d.mobile && !expandedNote) nav,
                  ],
                ),
        ),
      ],
    );
  }
}
