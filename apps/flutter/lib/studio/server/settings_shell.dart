import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/heading.dart';
import '../../reader/settings/route.dart';
import '../../ui/riding_title.dart';

class ServerShell extends StatelessWidget {
  const ServerShell(
    this.title,
    this.groups, {
    this.back,
    this.closes = false,
    super.key,
  });
  final String title;
  final List<Widget> groups;
  final VoidCallback? back;
  final bool closes;

  @override
  Widget build(BuildContext context) {
    final bottom = MediaQuery.paddingOf(context).bottom;
    return ColoredBox(
      color: preferenceBackground(context),
      child: UnderFloating(
        _heading(context),
        SingleChildScrollView(
          physics: const BouncingScrollPhysics(
            parent: AlwaysScrollableScrollPhysics(),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const HeadingRoom(),
              Padding(
                padding: EdgeInsets.fromLTRB(16, 10, 16, bottom),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: groups,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _heading(BuildContext context) {
    void leave() => Navigator.maybePop(context);
    final glass = GlassSurface(
      child: closes
          ? circle('Close', Icons.close_rounded, () {}, flat: true)
          : circle('Back', Icons.arrow_back_ios_new, back ?? leave, flat: true),
    );
    return Padding(
      padding: EdgeInsets.only(top: MediaQuery.paddingOf(context).top),
      child: SizedBox(
        height: SettingsHeading.height(context),
        child: GlassGroup(
          child: Stack(
            alignment: Alignment.center,
            children: [
              Positioned.fill(
                left: 68,
                right: 68,
                child: RidingTitle(
                  Center(
                    child: BarTitle(
                      Text(
                        title,
                        textAlign: TextAlign.center,
                        style: type(
                          17,
                          weight: FontWeight.w600,
                          tracking: -.12,
                          optical: true,
                          color: Tones.of(context).barInk,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              Positioned(
                left: closes ? null : 16,
                right: closes ? 16 : null,
                child: glass,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
