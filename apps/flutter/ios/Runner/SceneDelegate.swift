import Flutter
import UIKit

class SceneDelegate: FlutterSceneDelegate {
  override func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
                      options connectionOptions: UIScene.ConnectionOptions) {
    for activity in connectionOptions.userActivities where LibraryShelf.open(activity) { break }
    super.scene(scene, willConnectTo: session, options: connectionOptions)
  }

  override func scene(_ scene: UIScene, continue userActivity: NSUserActivity) {
    if !LibraryShelf.open(userActivity) {
      super.scene(scene, continue: userActivity)
    }
  }
}
