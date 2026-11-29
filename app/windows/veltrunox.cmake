# Builds the Rust library of the app and puts it, with the web app, next to the program.
# Needs Rust and, unless LLVM is installed in its usual place, LIBCLANG_PATH.

get_filename_component(VELTRUNOX_ROOT "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
if(DEFINED ENV{CARGO_TARGET_DIR})
  file(TO_CMAKE_PATH "$ENV{CARGO_TARGET_DIR}" VELTRUNOX_TARGET)
else()
  set(VELTRUNOX_TARGET "${VELTRUNOX_ROOT}/target")
endif()

# Cargo decides itself whether anything has to be built.
add_custom_target(veltrunox_bridge ALL
  COMMAND cargo build --manifest-path "${VELTRUNOX_ROOT}/Cargo.toml"
    -p veltrunox-client-bridge "$<$<NOT:$<CONFIG:Debug>>:--release>"
  COMMAND_EXPAND_LISTS
  VERBATIM)
add_dependencies(${BINARY_NAME} veltrunox_bridge)

install(FILES
  "${VELTRUNOX_TARGET}/$<IF:$<CONFIG:Debug>,debug,release>/veltrunox_client_bridge.dll"
  DESTINATION "${INSTALL_BUNDLE_LIB_DIR}"
  COMPONENT Runtime)

# The web app the server offers to browsers on the network (scripts/build-web.sh).
set(VELTRUNOX_WEB "${VELTRUNOX_ROOT}/app/build/web")
install(CODE "
  file(REMOVE_RECURSE \"${INSTALL_BUNDLE_LIB_DIR}/web\")
  if(EXISTS \"${VELTRUNOX_WEB}/index.html\")
    file(COPY \"${VELTRUNOX_WEB}/\" DESTINATION \"${INSTALL_BUNDLE_LIB_DIR}/web\")
  else()
    message(WARNING \"no web app in app/build/web; browsers will get nothing\")
  endif()
  " COMPONENT Runtime)
