export default {
  fetch(request) {
    const target = new URL(request.url);
    target.protocol = "https:";
    target.host = "everruns.com";
    target.pathname = "/agentd" + target.pathname;
    target.port = "";
    return Response.redirect(target.href, 301);
  },
};
