export default {
  fetch(request) {
    const target = new URL(request.url);
    target.protocol = "https:";
    target.host = "agentd.everruns.com";
    target.port = "";
    return Response.redirect(target.href, 301);
  },
};
