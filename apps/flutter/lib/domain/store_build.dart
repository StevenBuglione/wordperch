const storeBuild = bool.fromEnvironment('WORDPERCH_STORE_BUILD');

class PluginPowers {
  const PluginPowers({this.store = storeBuild});
  final bool store;
  bool get browse => !store;
  bool get install => !store;
  bool get develop => !store;
}
