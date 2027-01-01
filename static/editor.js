// Extras for the blog editor: keeps unsaved text in this browser, adds images,
// and fills in the date and address of a new post. Writing and saving also
// work without this script.
(function () {
  "use strict";

  var form = document.getElementById("post-form");
  if (!form) return;

  var MAX_BYTES = 2 * 1024 * 1024;
  var MAX_SIDE = 1600;
  var title = form.elements.title;
  var slug = form.elements.slug; // Only new posts have this field.
  var body = form.elements.body;

  // ---- Date and address of a new post ----

  // The server does the same when the field is empty.
  function slugFrom(text) {
    return text.split(/[^A-Za-z0-9]+/).filter(Boolean).join("-")
      .toLowerCase().slice(0, 80).replace(/-+$/, "");
  }

  if (slug) {
    var date = form.elements.date;
    if (!date.value) {
      var now = new Date();
      now.setMinutes(now.getMinutes() - now.getTimezoneOffset());
      date.value = now.toISOString().slice(0, 10);
    }
    var automatic = slug.value === slugFrom(title.value);
    title.addEventListener("input", function () {
      if (automatic) slug.value = slugFrom(title.value);
    });
    slug.addEventListener("input", function () {
      automatic = slug.value === "";
    });
  }

  // ---- Unsaved text ----

  var PREFIX = "samlike-editor:";
  var key = PREFIX + form.getAttribute("action");
  var fields = ["title", "slug", "date", "tags", "summary", "body", "opened"]
    .map(function (name) { return form.elements[name]; })
    .filter(Boolean);

  // Browsers can refuse to store things. The editor still works then.
  function stored(action) {
    try { return action(window.localStorage); }
    catch (_) { return null; }
  }
  function currentText() {
    var values = {};
    fields.forEach(function (field) { values[field.name] = field.value; });
    return JSON.stringify(values);
  }
  function remember() {
    var text = currentText();
    stored(function (storage) { storage.setItem(key, text); });
  }
  function forget(name) {
    stored(function (storage) { storage.removeItem(name); });
  }

  var saved = new URLSearchParams(location.search).get("saved");
  if (saved !== null) {
    forget(key);
    if (saved === "new") forget(PREFIX + "/admin/new");
    // Otherwise reloading this page later would drop newer text.
    history.replaceState(null, "", location.pathname);
  }

  var copy = stored(function (storage) { return storage.getItem(key); });
  // After a refused save, the form already has the latest text.
  var refused = document.querySelector(".banner.error");
  if (copy && copy !== currentText() && !refused) offer(copy);

  function offer(text) {
    var values = JSON.parse(text);
    var opened = form.elements.opened.value;
    var notice = document.createElement("p");
    notice.className = "banner";
    notice.append(values.opened === opened
      ? "This browser has unsaved text for this post. "
      : "This browser has unsaved text for this post, but the post was changed after "
        + "you wrote it. If you restore your text and save it, it replaces the newer version. ");
    [["Restore it", function () {
      fields.forEach(function (field) {
        if (field.name in values) field.value = values[field.name];
      });
      form.elements.opened.value = opened;
      automatic = false;
      remember();
    }], ["Discard it", function () {
      forget(key);
    }]].forEach(function (choice) {
      var button = document.createElement("button");
      button.type = "button";
      button.className = "button ghost";
      button.textContent = choice[0];
      button.addEventListener("click", function () {
        choice[1]();
        notice.remove();
      });
      notice.append(button);
    });
    form.before(notice);
  }

  form.addEventListener("input", function (event) {
    if (event.target.type !== "file") remember();
  });

  // ---- Images ----

  var picker = document.getElementById("image");
  var status = document.getElementById("image-status");
  document.getElementById("image-row").hidden = false;

  picker.addEventListener("change", function () {
    if (picker.files[0]) addImage(picker.files[0]);
    picker.value = "";
  });

  body.addEventListener("paste", function (event) {
    var file = event.clipboardData.files[0];
    if (!file || !file.type.startsWith("image/")) return;
    // Text copied from a document can come with a picture of itself.
    var types = Array.from(event.clipboardData.types);
    if (types.includes("text/plain") && types.includes("text/html")) return;
    event.preventDefault();
    addImage(file);
  });

  // A placeholder marks the spot, so that writing can go on meanwhile.
  function addImage(file) {
    var name = file.name.replace(/[\[\]]/g, "");
    var placeholder = "![Adding " + name + "…]()";
    insertParagraph(placeholder);
    status.textContent = "Adding " + name + "…";
    shrink(file).then(function (image) {
      if (image.size > MAX_BYTES) throw new Error("Images can be up to 2 MB.");
      var data = new FormData();
      data.append("image", image, file.name);
      return fetch("/admin/images", { method: "POST", body: data });
    }).then(function (response) {
      return response.text().then(function (text) {
        if (response.ok) return text;
        var type = response.headers.get("content-type") || "";
        throw new Error(type.startsWith("text/plain") ? text
          : "You may be logged out. Log in again in another tab, then retry.");
      });
    }).then(function (address) {
      replace(placeholder, "![" + name.replace(/\.[^.]*$/, "") + "](" + address + ")");
      status.textContent = "Added. Change the words in the [brackets] to describe "
        + "the image to people who can't see it.";
    }).catch(function (error) {
      replace(placeholder, "");
      status.textContent = "Not added. " + error.message;
    });
  }

  var cursorPlaced = false;
  body.addEventListener("focus", function () { cursorPlaced = true; });

  function insertParagraph(text) {
    var at = cursorPlaced ? body.selectionEnd : body.value.length;
    var before = body.value.slice(0, at);
    var gap = /(^|\n\n)$/.test(before) ? "" : before.endsWith("\n") ? "\n" : "\n\n";
    body.setRangeText(gap + text + "\n\n", at, at, "end");
    remember();
  }

  function replace(old, text) {
    var at = body.value.indexOf(old);
    if (at >= 0) body.setRangeText(text, at, at + old.length, "preserve");
    remember();
  }

  // Photos are always made again from their pixels, which drops the place and
  // time that phones store in them. Other images only if they are too large.
  function shrink(file) {
    var photo = file.type === "image/jpeg";
    if (file.type === "image/gif" || (!photo && file.size <= MAX_BYTES)) {
      return Promise.resolve(file);
    }
    var image = new Image();
    image.src = URL.createObjectURL(file);
    return image.decode().then(function () {
      var width = image.naturalWidth;
      var height = image.naturalHeight;
      var scale = Math.min(1, MAX_SIDE / Math.max(width, height));
      var canvas = document.createElement("canvas");
      canvas.width = Math.max(1, Math.round(width * scale));
      canvas.height = Math.max(1, Math.round(height * scale));
      canvas.getContext("2d").drawImage(image, 0, 0, canvas.width, canvas.height);
      return new Promise(function (resolve) {
        canvas.toBlob(resolve, file.type, 0.85);
      });
    }).catch(function () {
      return null;
    }).then(function (result) {
      URL.revokeObjectURL(image.src);
      if (!result) throw new Error("This browser can't read the image.");
      return result;
    });
  }

  // ---- Keep the server awake ----

  // The free server falls asleep after 15 minutes without visitors, and then
  // saving would take about a minute.
  setInterval(function () {
    if (!document.hidden) fetch("/healthz").catch(function () {});
  }, 10 * 60 * 1000);
})();
