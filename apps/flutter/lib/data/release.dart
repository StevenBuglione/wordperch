import 'api.dart';

/// The release scripts inject the same values as the server and native hosts.
/// A direct developer run without a build number cannot claim to be current.
const appVersion = String.fromEnvironment(
  'WORDPERCH_VERSION',
  defaultValue: 'dev',
);
const appBuild = int.fromEnvironment('WORDPERCH_BUILD');
String versionLabel(String version) =>
    version.startsWith('0.') ? '$version Beta' : version;
final appLabel = versionLabel(appVersion);

class ReaderRelease {
  const ReaderRelease(this.api);
  final Api api;

  Uri get notes => api.server.replace(
    pathSegments: [
      ...api.server.pathSegments.where((p) => p.isNotEmpty),
      'release-notes',
    ],
  );

  Future<int?> serverBuild() async {
    try {
      final response = await api.get(Operation.release);
      final build = response['build'];
      return build is int && build > 0 && build <= 2147483647 ? build : null;
    } on ApiFailure {
      return null;
    }
  }
}
