// One WebGL call that gl.js leaves out: whether drawing also writes depth.
miniquad_add_plugin({
  name: "depth",
  version: 1,
  register_plugin: function (importObject) {
    importObject.env.glDepthMask = function (on) { gl.depthMask(!!on); };
  },
});
